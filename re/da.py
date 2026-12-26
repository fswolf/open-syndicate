import sys, struct, collections
from le import *
import capstone
im = Img(EXE)
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
fx = dict((s, t) for s, t in im.fixups if isinstance(t, int))
xr = collections.defaultdict(list)
for s, t in fx.items(): xr[t].append(s)
NAMES = {}
def dis(a, n=40, stop_ret=False):
    code = im.read(a, n * 8)
    out = []
    for i in md.disasm(code, a):
        if len(out) >= n: break
        note = ''
        for k in range(i.address, i.address + i.size):
            if k in fx: note = '   ; -> %x %s' % (fx[k], NAMES.get(fx[k], ''))
        out.append('%06x  %-7s %s%s' % (i.address, i.mnemonic, i.op_str, note))
        if stop_ret and i.mnemonic in ('ret', 'retf'): break
    return '\n'.join(out)
def func_start(a):
    """Scan back for a plausible function start: after ret/jmp + alignment, Watcom style."""
    code = im.objs[0]; b = code['base']; m = code['mem']
    p = a - b
    while p > 0:
        if m[p-1] in (0xC3, 0x90, 0xCB) or (m[p-3] == 0xC2):
            # candidate; verify disassembles cleanly to a
            pos = p + b; ok = False
            for i in md.disasm(bytes(m[p:a-b+16]), pos):
                if i.address == a: ok = True; break
                if i.address > a: break
            if ok: return pos
        p -= 1
    return a
if __name__ == '__main__':
    args = [x for x in sys.argv[1:] if not x.upper().endswith(".EXE")]
    a = int(args[0], 16); n = int(args[1]) if len(args) > 1 else 40
    print(dis(a, n))
