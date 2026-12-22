#!/usr/bin/env python3
"""Compile faithful/actionscript and prove it against the original movies.

    python3 tools/swf/match.py <originals> [--out <dir>]

<originals> holds launcher.swf and presskit.swf (tools/fetch_originals.py).
Every authored script is compiled from source, put back in place of the original
bytecode, and the finished movie is compared with the original file. Artwork,
fonts, sounds and Adobe's bundled component classes are copied from the original.
Writes records/matching.tsv. Exits non-zero unless everything matches.
"""
import argparse,csv,hashlib,struct,sys,zlib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
sys.path[:0]=[str(ROOT/"tools"),str(ROOT/"tools"/"swf")]
from analyze import unpack,u16,u32
from as2c import compile_script,Error
from fetch_originals import config
SOURCE=ROOT/"faithful"/"actionscript"
SPRITES={11:"flvplayback",75:"background_{frame}",169:"pause_button",177:"play_button",183:"seek_bar"}

def tag_head(raw,code,size):
    """Same short/long header form as the original tag."""
    long=u16(raw,0)&63==63
    if not long and size>=63:raise ValueError("tag no longer fits its header")
    return struct.pack("<HI",code<<6|63,size) if long else struct.pack("<H",code<<6|size)

def rebuild(movie,data,report):
    """Reassemble a tag stream, compiling each script it contains."""
    def script(name,offset,original):
        path=SOURCE/movie/(name+".as")
        if not path.exists():raise SystemExit(f"no source for {movie}/{name} at {offset}")
        try:made=compile_script(path.read_text())
        except Error as e:raise SystemExit(f"{path.relative_to(ROOT)}: {e}")
        report.append((movie,offset,path.relative_to(ROOT).as_posix(),len(original),made==original,made,original));return made
    def walk(p,end,sprite):
        out=bytearray();frame=1
        while p<end:
            start=p;h=u16(data,p);p+=2;code,n=h>>6,h&63
            if n==63:n=u32(data,p);p+=4
            raw=data[start:p+n];body=data[p:p+n]
            if code==1:frame+=1
            if code==39:body=body[:4]+walk(p+4,p+n,u16(body,0))
            elif code==12:body=script((SPRITES[sprite] if sprite else "frame_{frame}").format(frame=frame),p,body)
            elif code==26 and body[0]&0x80:body=clip_actions(body,p,script)
            out+=tag_head(raw,code,len(body))+body;p+=n
        return bytes(out)
    first=8+(5+4*(data[8]>>3)+7)//8+4
    return data[:first]+walk(first,len(data),None)

def clip_actions(body,offset,script):
    # Named placement with one construct handler: the component's parameters.
    at=body.index(b"\x00\x00\x00\x00\x04\x00\x00\x00\x04\x00")
    name=body[:at].split(b"\0")[-2].decode()
    size=u32(body,at+10);code=body[at+14:at+14+size]
    made=script(f"{name}.construct",offset+at+14,code)
    return body[:at+10]+struct.pack("<I",len(made))+made+body[at+14+size:]

def pack(original,data):
    """Original container form. Returns the file and the zlib level that made it."""
    data=data[:4]+struct.pack("<I",len(data))+data[8:]
    if original[:3]==b"FWS":return b"FWS"+data[3:],None
    for level in(9,6,8,7,5,4,3,2,1):
        made=b"CWS"+data[3:8]+zlib.compress(data[8:],level)
        if made==original:return made,level
    return b"CWS"+data[3:8]+zlib.compress(data[8:],9),None

def main():
    ap=argparse.ArgumentParser();ap.add_argument("originals",type=Path);ap.add_argument("--out",type=Path);a=ap.parse_args()
    report=[];good=True
    for spec in config()["swf"]:
        original=(a.originals/(spec["id"]+".swf")).read_bytes()
        if hashlib.sha256(original).hexdigest()!=spec["sha256"]:raise SystemExit(f"wrong original {spec['id']}")
        data=unpack(original);made=rebuild(spec["id"],data,report)
        packed,level=pack(original,made);same=made==data;good&=same
        print(f"{spec['id']}.swf: movie {'IDENTICAL' if same else 'DIFFERS'} ({len(data):,} bytes); file {'IDENTICAL, SHA-256 '+hashlib.sha256(packed).hexdigest() if packed==original else 'compressed differently'}")
        if a.out:a.out.mkdir(parents=True,exist_ok=True);(a.out/(spec["id"]+".swf")).write_bytes(packed)
    for movie,offset,path,size,ok,made,original in report:
        note="match" if ok else "DIFFERS at %d"%next((i for i,(x,y) in enumerate(zip(made,original)) if x!=y),min(len(made),len(original)))
        print(f"  {path}: {size} bytes {note}")
    unused={p.relative_to(ROOT).as_posix() for p in SOURCE.rglob("*.as")}-{r[2] for r in report}
    if unused:raise SystemExit(f"sources without an original: {sorted(unused)}")
    with (ROOT/"records"/"matching.tsv").open("w",newline="") as f:
        w=csv.writer(f,delimiter="\t",lineterminator="\n");w.writerow(("build","offset","size","source","status","sha256"))
        for m,o,p,s,ok,_,orig in report:w.writerow((m,o,s,p,"matches" if ok else "compiles",hashlib.sha256(orig).hexdigest()))
    n=sum(r[4] for r in report);print(f"{n}/{len(report)} scripts, {sum(r[3] for r in report if r[4]):,}/{sum(r[3] for r in report):,} bytes match")
    sys.exit(not(good and n==len(report)))
if __name__=="__main__":main()
