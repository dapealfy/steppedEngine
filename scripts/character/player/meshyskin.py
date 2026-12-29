"""The two pictures of Meshy's skin as plain arrays, with their first row at the bottom: the one whose colours
the user chose (4K), and the sharp one that was made after it (8K) and has the same layout.

Reads assets/downloads/meshy/rafael-body-4k.glb and rafael-body-8k.glb, writes colour.npy and colour8.npy.
"""

import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

from places import ROOT, WORK


def picture(path, name):
    """The picture of the colours in a model's file."""
    data = open(path, 'rb').read()
    length = struct.unpack('<I', data[12:16])[0]
    about = json.loads(data[20:20 + length])
    rest = data[28 + length:]
    look = about['materials'][about['meshes'][0]['primitives'][0].get('material', 0)]
    image = about['images'][about['textures'][look['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]
    view = about['bufferViews'][image['bufferView']]
    begin = view.get('byteOffset', 0)
    file = f'{WORK}/{name}.' + ('png' if image.get('mimeType') == 'image/png' else 'jpg')
    with open(file, 'wb') as out:
        out.write(rest[begin:begin + view['byteLength']])
    read = bpy.data.images.load(file)
    wide, high = read.size
    pixels = np.empty(wide * high * 4, 'f')
    read.pixels.foreach_get(pixels)
    bpy.data.images.remove(read)
    os.remove(file)
    return (pixels.reshape(high, wide, 4)[..., :3] * 255 + 0.5).astype('u1')


for file, name in (('rafael-body-4k.glb', 'colour'), ('rafael-body-8k.glb', 'colour8')):
    colours = picture(f'{ROOT}/assets/downloads/meshy/{file}', name)
    np.save(f'{WORK}/{name}.npy', colours)
    print(name, colours.shape, 'on average', colours.reshape(-1, 3)[::97].mean(0).round(1))
