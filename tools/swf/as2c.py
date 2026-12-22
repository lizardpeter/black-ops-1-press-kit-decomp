#!/usr/bin/env python3
"""ActionScript 2 compiler emitting the bytecode Adobe Flash emitted for this movie.

Covers the language the press kit's own scripts use, and refuses anything else.
Rules below that are not implied by the SWF format were read off the original
bytecode; tools/swf/match.py proves them by comparing every byte.
"""
import re,struct

TOKEN=re.compile(r'''\s+|//[^\n]*|/\*.*?\*/|(?P<num>\d+\.\d+|\d+)|(?P<name>[A-Za-z_$][\w$]*)|(?P<str>"(?:[^"\\]|\\.)*")|(?P<op>\+\+|--|\+=|-=|==|!=|<=|>=|&&|\|\||[-+*/%<>=!?:;,.(){}\[\]])''',re.S)
KEYWORDS={"function","var","if","else","for","while","new","true","false"}
BINARY={"==":(3,0x49),"<":(4,0x48),">":(4,0x67),"+":(5,0x47),"-":(5,0x0B),"*":(6,0x0C),"/":(6,0x0D),"%":(6,0x3F)}
TIMELINE={"play":0x06,"stop":0x07,"prevFrame":0x05}
PROPERTIES={"_xmouse":20,"_ymouse":21}

class Error(Exception):pass

# ---- parsing: nodes are tuples, statements likewise
class Parser:
    def __init__(self,text):
        self.t=[];p=0
        while p<len(text):
            m=TOKEN.match(text,p)
            if not m:raise Error(f"line {text.count(chr(10),0,p)+1}: unexpected {text[p]!r}")
            if m.lastgroup:self.t.append((m.lastgroup,m[0],text.count("\n",0,p)+1))
            p=m.end()
        self.t.append(("end","",text.count("\n")+1));self.p=0
    def peek(self,k=0):return self.t[min(self.p+k,len(self.t)-1)]
    def fail(self,what):raise Error(f"line {self.peek()[2]}: expected {what}, found {self.peek()[1]!r}")
    def at(self,*v):return self.peek()[0]!="str" and self.peek()[1] in v
    def take(self,v):
        if not self.at(v):return False
        self.p+=1;return True
    def next(self):self.p+=1;return self.t[self.p-1][1]
    def need(self,v):
        if not self.take(v):self.fail(repr(v))
    def name(self):
        k,v,_=self.peek()
        if k!="name" or v in KEYWORDS:self.fail("a name")
        self.p+=1;return v
    def program(self):
        out=[]
        while self.peek()[0]!="end":out.append(self.statement())
        return out
    def block(self):
        if not self.take("{"):return [self.statement()]
        out=[]
        while not self.take("}"):out.append(self.statement())
        return out
    def function(self):
        args=[];self.need("(")
        while not self.take(")"):
            args.append(self.name())
            if not self.at(")"):self.need(",")
        if not self.at("{"):self.fail("'{'")
        return args,self.block()
    def statement(self):
        if self.take("function"):return ("function",self.name(),*self.function())
        if self.take("if"):
            self.need("(");c=self.expression();self.need(")");yes=self.block()
            return ("if",c,yes,self.block() if self.take("else") else [])
        if self.take("while"):
            self.need("(");c=self.expression();self.need(")");return ("loop",c,self.block())
        if self.take("for"):
            self.need("(");first=self.simple();self.need(";");c=self.expression();self.need(";");step=self.simple();self.need(")")
            return ("group",[first,("loop",c,self.block()+[step])])
        s=self.simple();self.need(";");return s
    def simple(self):
        if self.take("var"):
            n=self.name();self.need("=");return ("var",n,self.expression())
        e=self.expression()
        if self.at("++","--"):return ("step",e,self.next())
        if self.take("="):
            if e[0] not in("name","member","index"):self.fail("an assignable expression before '='")
            return ("set",e,self.expression())
        if self.at("+=","-="):
            # Flash evaluates the target twice, exactly like `a = a + b`.
            op=self.next()[0];return ("set",e,("binary",op,e,self.expression()))
        if e[0]!="call":self.fail("a statement")
        return ("do",e)
    def expression(self):
        c=self.binary(0)
        if not self.take("?"):return c
        a=self.expression();self.need(":");return ("choose",c,a,self.expression())
    def binary(self,level):
        a=self.unary()
        while self.peek()[0]=="op" and (self.peek()[1] in BINARY or self.at("!=")):
            op=self.peek()[1];n=3 if op=="!=" else BINARY[op][0]
            if n<=level:break
            self.p+=1;b=self.binary(n)
            a=("not",("binary","==",a,b)) if op=="!=" else ("binary",op,a,b)
        return a
    def unary(self):
        if self.take("!"):return ("not",self.unary())
        # Flash negates after multiplying and dividing: -(a) / 2 is 0 - (a / 2).
        if self.take("-"):return ("binary","-",("number",0),self.binary(5))
        return self.postfix(self.primary())
    def arguments(self):
        out=[];self.need("(")
        while not self.take(")"):
            out.append(self.expression())
            if not self.at(")"):self.need(",")
        return out
    def primary(self):
        k,v,_=self.peek()
        if k=="num":self.p+=1;return ("number",float(v) if "." in v else int(v))
        if k=="str":self.p+=1;return ("string",re.sub(r"\\(.)",lambda m:{"n":"\n","r":"\r","t":"\t"}.get(m[1],m[1]),v[1:-1]))
        if self.take("true"):return ("bool",1)
        if self.take("false"):return ("bool",0)
        if self.take("("):e=self.expression();self.need(")");return e
        if self.take("["):self.need("]");return ("array",)
        if self.take("function"):return ("lambda",*self.function())
        if self.take("new"):n=self.name();return ("new",n,self.arguments())
        return ("name",self.name())
    def postfix(self,e):
        while True:
            if self.take("."):e=("member",e,self.name())
            elif self.take("["):e=("index",e,self.expression());self.need("]")
            elif self.at("("):e=("call",e,self.arguments())
            else:return e

def names(node):
    """Every variable name read or written in a function body, not nested ones."""
    if isinstance(node,list):return set().union(*map(names,node))
    if not isinstance(node,tuple) or node[0] in("lambda","function"):return set()
    return ({node[1]} if node[0]=="name" else set()).union(*(names(x) for x in node[1:]))

# ---- code generation
class Code:
    def __init__(self,pool,registers=None):
        self.b=bytearray();self.pool=pool;self.registers=registers or {};self.open=None
    # Consecutive pushes share one action until another action or a branch target.
    def push(self,item):
        if self.open is None:self.open=len(self.b);self.b+=b"\x96\0\0"
        self.b+=item;struct.pack_into("<H",self.b,self.open+1,len(self.b)-self.open-3)
    def text(self,s):
        if s not in self.pool:self.pool.append(s)
        i=self.pool.index(s);self.push(bytes([8,i]) if i<256 else b"\x09"+struct.pack("<H",i))
    def number(self,v):
        # Flash writes a literal zero, including a zero argument count, as a double.
        if isinstance(v,int) and v:self.push(b"\x07"+struct.pack("<i",v))
        else:d=struct.pack("<d",v);self.push(b"\x06"+d[4:]+d[:4])
    def op(self,code,data=None):
        self.open=None;self.b.append(code)
        if data is not None:self.b+=struct.pack("<H",len(data))+data
    def branch(self,code):self.op(code,b"\0\0");return len(self.b)
    def land(self,at,target=None):
        self.open=None;struct.pack_into("<h",self.b,at-2,(len(self.b) if target is None else target)-at)

    def expr(self,e):
        k=e[0]
        if k=="number":self.number(e[1])
        elif k=="string":self.text(e[1])
        elif k=="bool":self.push(bytes([5,e[1]]))
        elif k=="name":
            if e[1] in self.registers:self.push(bytes([4,self.registers[e[1]]]))
            elif e[1] in PROPERTIES:self.text("");self.push(b"\x07"+struct.pack("<i",PROPERTIES[e[1]]));self.op(0x22)
            else:self.text(e[1]);self.op(0x1C)
        elif k=="member":self.expr(e[1]);self.text(e[2]);self.op(0x4E)
        elif k=="index":self.expr(e[1]);self.expr(e[2]);self.op(0x4E)
        elif k=="binary":self.expr(e[2]);self.expr(e[3]);self.op(BINARY[e[1]][1])
        elif k=="not":self.expr(e[1]);self.op(0x12)
        elif k=="array":self.number(0);self.op(0x42)
        elif k=="new":self.args(e[2]);self.text(e[1]);self.op(0x40)
        elif k=="lambda":self.function("",e[1],e[2])
        elif k=="choose":
            # The false value comes first; the condition jumps over it.
            self.expr(e[1]);yes=self.branch(0x9D);self.expr(e[3]);end=self.branch(0x99)
            self.land(yes);self.expr(e[2]);self.land(end)
        elif k=="call":self.call(e)
        else:raise Error(f"unsupported expression {k}")
    def args(self,a):
        for x in reversed(a):self.expr(x)
        self.number(len(a))
    def call(self,e):
        _,f,a=e;self.args(a)
        if f[0]=="member":self.expr(f[1]);self.text(f[2]);self.op(0x52)
        elif f[0]=="name":self.text(f[1]);self.op(0x3D)
        else:raise Error("unsupported call target")
    def builtin(self,e):
        """Calls Flash compiles to timeline and browser actions."""
        _,f,a=e
        if f[0]!="name":return False
        n=f[1];s=[x[1] if x[0]=="string" else None for x in a];z=lambda *t:b"".join(x.encode()+b"\0" for x in t)
        if n in TIMELINE and not a:self.op(TIMELINE[n])
        elif n=="gotoAndPlay" and len(s)==1 and s[0]:self.op(0x8C,z(s[0]));self.op(0x06)
        elif n=="getURL" and len(s) in(1,2) and None not in s:self.op(0x83,z(s[0],s[1] if len(s)==2 else ""))
        elif n=="fscommand" and len(s) in(1,2) and None not in s:self.op(0x83,z("FSCommand:"+s[0],s[1] if len(s)==2 else ""))
        elif n in TIMELINE or n in("gotoAndPlay","gotoAndStop","getURL","fscommand"):raise Error(f"unsupported form of {n}()")
        else:return False
        return True
    def statement(self,s):
        k=s[0]
        if k=="group":self.body(s[1])
        elif k=="function":self.function(*s[1:])
        elif k=="var":self.text(s[1]);self.expr(s[2]);self.op(0x3C)
        elif k=="do":
            if not self.builtin(s[1]):self.call(s[1]);self.op(0x17)
        elif k in("set","step"):
            t=s[1]
            if t[0]=="name":
                if t[1] in self.registers:raise Error(f"assignment to register {t[1]}")
                self.text(t[1]);last=0x1D
            else:
                self.expr(t[1]);self.text(t[2]) if t[0]=="member" else self.expr(t[2]);last=0x4F
            if k=="set":self.expr(s[2])
            else:self.expr(t);self.op(0x50 if s[2]=="++" else 0x51)
            self.op(last)
        elif k=="if":
            self.expr(s[1]);self.op(0x12);no=self.branch(0x9D);self.body(s[2])
            if s[3]:end=self.branch(0x99);self.land(no);self.body(s[3]);self.land(end)
            else:self.land(no)
        elif k=="loop":
            self.open=None;top=len(self.b)
            self.expr(s[1]);self.op(0x12);out=self.branch(0x9D);self.body(s[2]);self.land(self.branch(0x99),top);self.land(out)
        else:raise Error(f"unsupported statement {k}")
    def body(self,b):
        for s in b:self.statement(s)
    def function(self,name,args,body):
        used=names(body);registers={}
        # `this`, `_root` and parameters live in registers, in that order. A
        # function using none of them keeps the older DefineFunction form.
        for special in("this","_root"):
            if special in used:registers[special]=len(registers)+1
        for a in args:registers[a]=len(registers)+1
        inner=Code(self.pool,registers);inner.body(body)
        head=name.encode()+b"\0"+struct.pack("<H",len(args))
        if registers:
            flags=0x28|(0x01 if "this" in used else 0x02)|(0x40 if "_root" in used else 0)
            head+=struct.pack("<BH",len(registers)+1,flags)+b"".join(bytes([registers[a]])+a.encode()+b"\0" for a in args)
        self.op(0x8E if registers else 0x9B,head+struct.pack("<H",len(inner.b)));self.b+=inner.b

def compile_script(text):
    """Source of one frame or clip event -> its complete action block."""
    pool=[];c=Code(pool);c.body(Parser(text).program());out=bytearray()
    if pool:
        data=struct.pack("<H",len(pool))+b"".join(s.encode()+b"\0" for s in pool)
        out+=b"\x88"+struct.pack("<H",len(data))+data
    return bytes(out+c.b+b"\0")
