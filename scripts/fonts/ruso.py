"""Makes the letters that money is written with on Nirwana.

    /usr/bin/python3 scripts/fonts/ruso.py crates/app/fonts

What a ruso is worth nobody can say, so all money is counted in thousands: 250K. That K is the
sign for money. As the dollar is an S with a line through it that one only sees above and below,
it is a K with two lines through it that one only sees at its sides. It takes the place of the
sign for kip, U+20AD, which is a K with one line. ruso-regular.ttf and ruso-bold.ttf have only
this sign, and stand behind TeX Gyre Heros.

All of it is drawn here, from straight pieces with round corners. Nothing comes from another font.
"""

import struct
import sys
from pathlib import Path

UNITS = 1000
SIGN = 0x20AD


def corner(points, index, radius):
    """Where the bend at a corner begins and ends."""
    here, out = points[index], []
    for other in (points[index - 1], points[(index + 1) % len(points)]):
        dx, dy = other[0] - here[0], other[1] - here[1]
        length = (dx * dx + dy * dy) ** 0.5
        share = min(radius, 0.5 * length) / length
        out.append((here[0] + dx * share, here[1] + dy * share))
    return out


def shape(points, hole=False):
    """A closed line around `points`: (x, y) or (x, y, how round the corner is)."""
    places = [(p[0], p[1]) for p in points]
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(places, places[1:] + places[:1]))
    # What is filled goes around like the hands of a clock, and a hole the other way.
    if (area > 0) != hole:
        points, places = points[::-1], places[::-1]
    line = []
    for index, point in enumerate(points):
        radius = point[2] if len(point) > 2 else 0
        if radius:
            first, last = corner(places, index, radius)
            line += [(*first, True), (*places[index], False), (*last, True)]
        else:
            line.append((*places[index], True))
    return [(round(x), round(y), on) for x, y, on in line]


def box(x0, y0, x1, y1, r=0, hole=False):
    return shape([(x0, y0, r), (x1, y0, r), (x1, y1, r), (x0, y1, r)], hole)


def moved(lines, by):
    return [[(x + by, y, on) for x, y, on in line] for line in lines]


def text_sign(left, stem, arm, leg, wide, high, ledge, thick, apart, room):
    """The sign as it stands among other letters: `left` to `stem` is the stem of its K, `arm` and
    `leg` are where the edges of both arms run, and the two lines are `thick`, `apart` and reach
    out by `ledge`."""
    (low, top), (inner, joint), (foot, toe) = arm, leg, wide
    lines = [
        box(left, 0, stem, high),
        shape([(stem - 1, low), (stem - 1, top), (foot[0], high), (foot[1], high)]),
        shape([inner, joint, (toe[1], 0), (toe[0], 0)]),
    ]
    for y in (0.5 * (high + apart), 0.5 * (high - apart) - thick):
        lines.append(box(left - ledge, y, left + 2, y + thick))
        lines.append(box(joint[0] - 4, y, max(foot[1], toe[1]) + room, y + thick))
    return lines


def glyph(lines):
    if not lines:
        return b'', (0, 0, 0, 0)
    points = [p for line in lines for p in line]
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    around = (min(xs), min(ys), max(xs), max(ys))
    data = struct.pack('>h4h', len(lines), *around)
    end = -1
    for line in lines:
        end += len(line)
        data += struct.pack('>H', end)
    data += struct.pack('>H', 0) + bytes(1 if p[2] else 0 for p in points)
    for axis in (0, 1):
        before = 0
        for p in points:
            data += struct.pack('>h', p[axis] - before)
            before = p[axis]
    return data + b'\0' * (-len(data) % 4), around


def write(path, name, style, letters, up, down, weight):
    """`letters` has for each character how far the pen goes on, and its lines."""
    empty = [box(60, 0, 440, 700), box(110, 50, 390, 650, hole=True)]
    codes = sorted(letters)
    glyphs = [(500, empty)] + [letters[code] for code in codes]
    data = [glyph(lines) for _, lines in glyphs]
    loca, at = [0], 0
    for body, _ in data:
        at += len(body)
        loca.append(at)
    around = [a for body, a in data if body]
    low = (min(a[0] for a in around), min(a[1] for a in around))
    high = (max(a[2] for a in around), max(a[3] for a in around))
    count, wide = len(glyphs), max(a for a, _ in glyphs)
    starts = codes + [0xFFFF]
    segments = len(starts)
    power = 1
    while power * 2 <= segments:
        power *= 2
    two = segments * 2
    mapped = struct.pack('>4H', two, power * 2, power.bit_length() - 1, two - power * 2)
    mapped += struct.pack(f'>{segments}H', *starts) + b'\0\0' + struct.pack(f'>{segments}H', *starts)
    mapped += struct.pack(f'>{segments}H', *[(i + 1 - c) % 65536 for i, c in enumerate(codes)], 1)
    mapped += struct.pack(f'>{segments}H', *[0] * segments)
    mapped = struct.pack('>3H', 4, len(mapped) + 6, 0) + mapped
    said = {1: name, 2: style, 3: f'{name} {style}', 4: f'{name} {style}', 5: 'Version 1.0', 6: f'{name}-{style}'}
    words = [(key, text.encode('utf-16-be')) for key, text in sorted(said.items())]
    naming, place = struct.pack('>3H', 0, len(words), 6 + 12 * len(words)), 0
    for key, text in words:
        naming += struct.pack('>6H', 3, 1, 0x409, key, len(text), place)
        place += len(text)
    naming += b''.join(text for _, text in words)
    average = sum(a for a, _ in glyphs) // count
    os2 = struct.pack('>HhHHH', 4, average, weight, 5, 0) + struct.pack('>10h', 650, 600, 0, 75, 650, 600, 0, 350, 50, 250)
    os2 += struct.pack('>h', 0) + bytes(10) + struct.pack('>4I', 0, 0, 0, 0) + b'NIRW'
    os2 += struct.pack('>3H', 0x20 if weight > 600 else 0x40, codes[0], codes[-1]) + struct.pack('>3h', up, down, 0)
    os2 += struct.pack('>2H', up, -down) + struct.pack('>2I', 1, 0) + struct.pack('>2h3H', 520, 700, 0, 32, 1)
    tables = {
        b'OS/2': os2,
        b'cmap': struct.pack('>2H', 0, 1) + struct.pack('>2HI', 3, 1, 12) + mapped,
        b'glyf': b''.join(body for body, _ in data),
        b'head': struct.pack('>4I2H2q4h2H3h', 0x10000, 0x10000, 0, 0x5F0F3CF5, 3, UNITS, 0, 0, *low, *high, 0, 8, 2, 1, 0),
        b'hhea': struct.pack('>I3hH11hH', 0x10000, up, down, 0, wide, low[0], 0, high[0], 1, 0, 0, 0, 0, 0, 0, 0, count),
        b'hmtx': b''.join(struct.pack('>Hh', a, around[0]) for (a, _), (_, around) in zip(glyphs, data)),
        b'loca': struct.pack(f'>{count + 1}I', *loca),
        b'maxp': struct.pack('>I14H', 0x10000, count, 256, 16, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0),
        b'name': naming,
        b'post': struct.pack('>IihhI4I', 0x30000, 0, -75, 50, 0, 0, 0, 0, 0),
    }
    total = lambda it: sum(struct.unpack(f'>{len(it) // 4}I', it)) % 2**32
    power, number = 16 * 2 ** (len(tables).bit_length() - 1), len(tables)
    file = struct.pack('>I4H', 0x10000, number, power, len(tables).bit_length() - 1, 16 * number - power)
    place, bodies = 12 + 16 * number, b''
    for tag, body in sorted(tables.items()):
        padded = body + b'\0' * (-len(body) % 4)
        file += tag + struct.pack('>3I', total(padded), place + len(bodies), len(body))
        bodies += padded
        if tag == b'head':
            head = place + len(bodies) - len(padded)
    file += bodies
    whole = (0xB1B0AFBA - total(file)) % 2**32
    Path(path).write_bytes(file[:head + 8] + struct.pack('>I', whole) + file[head + 12:])


def main(folder):
    regular = text_sign(79, 172, (239, 361), ((297, 366), (360, 430)), ((535, 655), (549, 657)), 729, 72, 56, 92, 14)
    bold = text_sign(74, 224, (196, 394), ((318, 300), (420, 446)), ((512, 688), (538, 716)), 729, 78, 78, 74, 14)
    for name, style, letters, up, down, weight in [
        ('ruso-regular', 'Regular', {SIGN: (740, moved(regular, 28))}, 1148, -284, 400),
        ('ruso-bold', 'Bold', {SIGN: (800, moved(bold, 34))}, 1125, -307, 700),
    ]:
        write(Path(folder) / f'{name}.ttf', 'Ruso', style, letters, up, down, weight)


if __name__ == '__main__':
    main(sys.argv[1])
