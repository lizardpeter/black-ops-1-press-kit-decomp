#!/usr/bin/env python3
"""Prepare static artwork-only SWFs for offline PNG rasterization; never execute them."""
import struct,sys,hashlib
from pathlib import Path
from analyze import unpack,u16,u32
DEFINITIONS={2,6,7,8,10,11,13,14,17,20,21,22,23,32,33,34,35,36,37,39,46,48,56,60,62,69,73,74,75,76,77,78,83,84,87,88,90,91}
def tag(code,data=b""):
    n=len(data)
    return (struct.pack("<H",(code<<6)|n) if n<63 else struct.pack("<HI",(code<<6)|63,n))+data
def tags(b,p,end):
    while p+2<=end:
        off=p;h=u16(b,p);p+=2;code,n=h>>6,h&63
        if n==63:n=u32(b,p);p+=4
        e=p+n
        if e>end:raise ValueError("truncated tag")
        yield off,code,b[p:e];p=e
        if code==0:return
def strip_sprite(body):
    # Remove script actions from every nested timeline; drawing tags preserved.
    return body[:4]+b"".join(tag(c,strip_sprite(d) if c==39 else d) for _,c,d in tags(body,4,len(body)) if c not in (12,59))
def button_state(body,bit):
    """DefineButton2 whose resting (up) state shows another state's records."""
    b=bytearray(body);p=5;n=0
    if not u16(b,3):end=len(b)
    else:end=3+u16(b,3)
    def skip(p,alpha=None):
        # MATRIX, or CXFORMWITHALPHA when alpha is set; both are byte aligned.
        bits=int.from_bytes(b[p:p+40].ljust(40,b"\0"),"big");pos=0
        def take(k):
            nonlocal pos
            v=bits>>(320-pos-k)&((1<<k)-1);pos+=k;return v
        if alpha:
            terms=take(1)+take(1);k=take(4);take(4*k*terms)
        else:
            for _ in range(2):
                if take(1):k=take(5);take(2*k)
            k=take(5);take(2*k)
        return p+(pos+7)//8
    while b[p]:
        flags=b[p]
        if flags&0x30:raise ValueError("unsupported button filter/blend record")
        # A zero flag byte would end the list, so unused records stay hit-only.
        b[p]=(flags&~1|bool(flags&bit)) or 8;n+=1
        p=skip(skip(p+5),alpha=True)
        if p>=end:raise ValueError("invalid button records")
    if p+1!=end or not n:raise ValueError("button record boundary")
    return bytes(b)
def empty_text(body):
    """DefineEditText without its authoring placeholder; the player draws the value."""
    n=body[2]>>3;p=2+(5+4*n+7)//8
    if not body[p]&0x80:return body
    end=body.rfind(b"\0",0,len(body)-1)+1
    return body[:p]+bytes([body[p]&0x7f])+body[p+1:end]
def with_state(body,bit):
    return b"".join(tag(c,button_state(d,bit) if c==34 else d) for _,c,d in tags(body,0,len(body)))
def write(out,b,header_end,frame_count,body):
    header=b[8:header_end-2]+struct.pack("<H",frame_count)
    out.write_bytes(b"FWS"+b[3:4]+struct.pack("<I",8+len(header)+len(body))+header+body)
def main():
    path,out=Path(sys.argv[1]),Path(sys.argv[2])
    data=path.read_bytes()
    if hashlib.sha256(data).hexdigest()!="1521acdea7d20691da8d917c0e306ce9e39208406377c836b68bc457400c8d8e":raise ValueError("wrong SWF")
    b=unpack(data);header_end=8+(5+4*(b[8]>>3)+7)//8+4
    all_tags=list(tags(b,header_end,len(b)));out.mkdir(parents=True,exist_ok=True)
    defs=[];fg=[];removed=0;bg_count=None
    for off,c,d in all_tags:
        if c==39:
            if u16(d,0)==75:bg_count=u16(d,2)
            d=strip_sprite(d)
        if c in DEFINITIONS:defs.append(tag(c,empty_text(d) if c==37 else d))
        if off==2379730:
            if c!=26 or u16(d,1)!=1 or u16(d,3)!=75:raise ValueError("background placement identity")
            removed+=1;continue
        if c not in (12,59):fg.append(tag(c,d))
    if removed!=1 or bg_count!=221:raise ValueError("original background mismatch")
    # Variants with every button resting in its over (2) or down (4) state.
    def states(name,count,body):
        write(out/(name+".swf"),b,header_end,count,body)
        for state,bit in (("over",2),("down",4)):write(out/f"{name}_{state}.swf",b,header_end,count,with_state(body,bit))
    states("foreground",105,b"".join(fg))
    # Use a synthetic root displaying the original character at its local origin.
    # Matrix 0 is identity, depth 1, PlaceObject2 HasCharacter+HasMatrix.
    for name,cid,count in (("background",75,bg_count),("video_controls",191,1),("gallery_controls",240,1)):
        body=b"".join(defs)+tag(26,struct.pack("<BHHB",6,1,cid,0))+tag(1)*count+tag(0)
        if name=="background":write(out/(name+".swf"),b,header_end,count,body)
        else:states(name,count,body)
    print("Generated 105 foreground frames, 221 background frames and 2 control layers, with button states")
if __name__=="__main__":main()
