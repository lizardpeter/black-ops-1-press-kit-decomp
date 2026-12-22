#!/usr/bin/env python3
"""The compiler must keep apart sources that Flash compiled differently."""
from as2c import compile_script as c,Error
def differ(a,b):assert c(a)!=c(b),(a,b)
def same(a,b):assert c(a)==c(b),(a,b)
def refuse(s):
    try:c(s)
    except Error:return
    raise AssertionError(f"accepted {s!r}")
differ("a = 0;","a = 1;");differ("a = b;","a = c;");differ("a = -(b) / 2;","a = (-(b)) / 2;")
differ("f = function() { x = 1; };","f = function() { this.x = 1; };")
differ("a = b ? c : d;","a = b ? d : c;");differ("a.b = 1;","a = 1;");differ("stop();","play();")
same("a += 2;","a = a + 2;");same("a = b; // note","a=b;");same("for (i = 0; i < n; i++) { f(i); }","i = 0; while (i < n) { f(i); i++; }")
assert c("stop();")==b"\x07\0"
# Literal zero is a double, other integers are 32-bit.
assert c("a = 0;")==b"\x88\x04\0\x01\0a\0\x96\x0b\0\x08\0\x06"+bytes(8)+b"\x1d\0"
assert c("a = 7;")==b"\x88\x04\0\x01\0a\0\x96\x07\0\x08\0\x07\x07\0\0\0\x1d\0"
for bad in("a = ;","a + b;","stop()","gotoAndStop(3);","a = b && c;","var x;","\u00e9 = 1;"):refuse(bad)
print("compiler tests passed")
