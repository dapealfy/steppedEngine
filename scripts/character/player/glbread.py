"""The pieces of a character's file, back in Blender's axes.
"""

import json
import struct

import numpy as np


def read(path):
    d = open(path, 'rb').read()
    n = struct.unpack('<I', d[12:16])[0]
    j = json.loads(d[20:20 + n])
    b = d[28 + n:]
    T = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}
    K = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}

    def get(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        k = K[a['type']]
        q = np.frombuffer(b, T[a['componentType']], a['count'] * k, v.get('byteOffset', 0) + a.get('byteOffset', 0))
        return q.reshape(-1, k) if k > 1 else q
    back = lambda p: np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1).astype('f8')
    out = []
    for p in j['meshes'][0]['primitives']:
        a = p['attributes']
        I = get(p['indices'])
        out.append(
            dict(
                kind=j['materials'][p['material']]['name'], mode=p['mode'], p=back(get(a['POSITION'])),
                n=back(get(a['NORMAL'])), uv=get(a['TEXCOORD_0']).astype('f8'),
                open=get(a['COLOR_0'])[:, 0].astype('f8'), j=get(a['JOINTS_0']).astype(int),
                w=get(a['WEIGHTS_0']).astype('f8'), t=I.reshape(-1, 3 if p['mode'] == 4 else 2).astype(int),
                look=j['materials'][p['material']]
            )
        )
    return (out, j)
