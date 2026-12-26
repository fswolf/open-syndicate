"""LE (DOS/4GW) loader: flat image with fixups applied + fixup list."""
import struct, pickle, os
def load(path):
    d = open(path, 'rb').read()
    le = struct.unpack_from('<I', d, 0x3C)[0]
    assert d[le:le+2] == b'LE'
    u32 = lambda o: struct.unpack_from('<I', d, le + o)[0]
    npages, eip_obj, eip, psize, last = u32(0x14), u32(0x18), u32(0x1C), u32(0x28), u32(0x2C)
    objtab, nobj, pagemap = le + u32(0x40), u32(0x44), le + u32(0x48)
    fixpage, fixrec, datapages = le + u32(0x68), le + u32(0x6C), u32(0x80)
    objs = []
    for i in range(nobj):
        vsize, base, flags, pidx, pcnt, _ = struct.unpack_from('<6I', d, objtab + i * 24)
        objs.append(dict(n=i + 1, vsize=vsize, base=base, flags=flags, pidx=pidx, pcnt=pcnt, mem=bytearray(vsize + psize)))
    page_addr = {}
    for o in objs:
        for k in range(o['pcnt']):
            lp = o['pidx'] + k                      # logical page, 1-based
            e = d[pagemap + (lp - 1) * 4: pagemap + lp * 4]
            phys = (e[0] << 16) | (e[1] << 8) | e[2]
            n = last if lp == npages else psize
            if phys:
                src = datapages + (phys - 1) * psize
                o['mem'][k * psize: k * psize + n] = d[src: src + n]
            page_addr[lp] = (o, k * psize)
    fixups = []
    for lp in range(1, npages + 1):
        a, b = struct.unpack_from('<2I', d, fixpage + (lp - 1) * 4)
        p, end = fixrec + a, fixrec + b
        o, poff = page_addr[lp]
        while p < end:
            st, fl = d[p], d[p + 1]; p += 2
            if st & 0x20:
                cnt = d[p]; p += 1; srcs = None
            else:
                srcs = [struct.unpack_from('<h', d, p)[0]]; p += 2
            assert fl & 3 == 0, 'non-internal fixup'
            if fl & 0x40: tobj = struct.unpack_from('<H', d, p)[0]; p += 2
            else: tobj = d[p]; p += 1
            toff = None
            if st & 0xF != 2:
                if fl & 0x10: toff = struct.unpack_from('<I', d, p)[0]; p += 4
                else: toff = struct.unpack_from('<H', d, p)[0]; p += 2
            if srcs is None:
                srcs = list(struct.unpack_from(f'<{cnt}h', d, p)); p += 2 * cnt
            for s in srcs:
                kind = st & 0xF
                if kind == 7:
                    tgt = objs[tobj - 1]['base'] + toff
                    if 0 <= poff + s and poff + s + 4 <= len(o['mem']):
                        struct.pack_into('<I', o['mem'], poff + s, tgt)
                    fixups.append((o['base'] + poff + s, tgt))
                else:
                    fixups.append((o['base'] + poff + s, ('kind', kind, tobj, toff)))
    return dict(objs=objs, fixups=fixups, entry=objs[eip_obj - 1]['base'] + eip)
class Img:
    def __init__(s, path):
        import tempfile, hashlib
        cache = os.path.join(tempfile.gettempdir(), 'open-syndicate-' + hashlib.md5(os.path.abspath(path).encode()).hexdigest()[:8] + '.pkl')
        if os.path.exists(cache): r = pickle.load(open(cache, 'rb'))
        else: r = load(path); pickle.dump(r, open(cache, 'wb'))
        s.objs, s.fixups, s.entry = r['objs'], r['fixups'], r['entry']
    def obj(s, a):
        for o in s.objs:
            if o['base'] <= a < o['base'] + o['vsize']: return o
    def read(s, a, n):
        o = s.obj(a); return bytes(o['mem'][a - o['base']: a - o['base'] + n])
    def u32(s, a): return struct.unpack('<I', s.read(a, 4))[0]
    def u16(s, a): return struct.unpack('<H', s.read(a, 2))[0]
import sys
EXE = sys.argv[1] if len(sys.argv) > 1 and sys.argv[1].upper().endswith('.EXE') else 'syndicate/SYNDICAT/MAIN.EXE'
