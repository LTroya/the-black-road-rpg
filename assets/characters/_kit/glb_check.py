import json, struct, sys
def check(path):
    data = open(path, 'rb').read()
    jlen = struct.unpack('<I', data[12:16])[0]
    js = json.loads(data[20:20 + jlen])
    bin_off = 20 + jlen + 8
    def acc(i):
        a = js['accessors'][i]; bv = js['bufferViews'][a['bufferView']]
        n = {'SCALAR': 1, 'VEC3': 3, 'VEC4': 4}[a['type']]
        off = bin_off + bv.get('byteOffset', 0) + a.get('byteOffset', 0)
        vals = struct.unpack('<' + 'f' * n * a['count'], data[off:off + 4 * n * a['count']])
        return [vals[k:k + n] for k in range(0, len(vals), n)]
    names = {i: n.get('name') for i, n in enumerate(js['nodes'])}
    print(path.split('/')[-1], 'skins', len(js.get('skins', [])), 'joints', len(js['skins'][0]['joints']) if js.get('skins') else 0)
    for an in js.get('animations', []):
        moving = 0
        for ch in an['channels']:
            out = acc(an['samplers'][ch['sampler']]['output'])
            if max(max(abs(a - b) for a, b in zip(o, out[0])) for o in out) > 1e-3:
                moving += 1
        print(f"  anim {an['name']:<14} channels {len(an['channels']):>3}  moving {moving}")
for p in sys.argv[1:]:
    check(p)
