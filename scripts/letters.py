#!/usr/bin/env python3
"""Writes the letters of a few typefaces as triangles to assets/town/letters.json, for whatever
has to be sharp from very close: forms, cards and painted boards. The typefaces are those of
scripts/banners/kit.py, which only needs to have fetched them once. The file is kept in the
repository, so this only has to run again to add a typeface or a letter."""

import json
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "assets" / "downloads" / "fonts"
FACES = {
    "print": ("Poppins-Medium", 4),
    "heavy": ("Poppins-ExtraBold", 5),
    "marker": ("PermanentMarker-Regular", 3),
    "brush": ("CaveatBrush-Regular", 3),
}
LETTERS = "".join(map(chr, range(33, 127))) + "é–•"
# Whole lines in Balinese script, each under a letter of its own. A vowel stands before, above or
# below its letter there, and a letter may hang below another one, so these are glyphs of the
# typeface that comes with macOS, and where each begins, as CoreText sets them: P is "Pos Polisi".
LINES = {
    "bali": ("/System/Library/Fonts/Supplemental/NotoSerifBalinese-Regular.ttf", 3, {
        "P": (5934, ((67, 0), (199, 483), (67, 1523), (55, 2006), (150, 2814), (58, 3456), (51, 3903), (59, 4817), (55, 5126), (59, 5814))),
    }),
}


class Font:
    """As much of a TrueType file as outlines need."""

    def __init__(self, path):
        self.data = path.read_bytes()
        count = self.number("H", 4)
        self.tables = {}
        for index in range(count):
            tag, _, start, _ = struct.unpack_from(">4sIII", self.data, 12 + 16 * index)
            self.tables[tag.decode()] = start
        self.em = self.number("H", self.tables["head"] + 18)
        self.long = self.number("h", self.tables["head"] + 50)
        self.wide = self.number("H", self.tables["hhea"] + 34)
        self.codes = self.read_codes()

    def number(self, kind, at):
        return struct.unpack_from(">" + kind, self.data, at)[0]

    def read_codes(self):
        """Which glyph stands for which character, from a table of format 4."""
        start = self.tables["cmap"]
        for index in range(self.number("H", start + 2)):
            at = start + self.number("I", start + 4 + 8 * index + 4)
            if self.number("H", at) != 4:
                continue
            segments = self.number("H", at + 6) // 2
            row = lambda which, kind="H": struct.unpack_from(f">{segments}{kind}", self.data, at + 14 + 2 * segments * which + (2 if which else 0))
            ends, starts, shifts, ranges = row(0), row(1), row(2, "h"), row(3)
            codes = {}
            for number, (end, first, shift, offset) in enumerate(zip(ends, starts, shifts, ranges)):
                for code in range(first, min(end, 0x2122) + 1):
                    glyph = code
                    if offset:
                        place = at + 16 + 6 * segments + 2 * number + offset + 2 * (code - first)
                        glyph = self.number("H", place)
                        if glyph == 0:
                            continue
                    codes[code] = (glyph + shift) & 0xFFFF
            return codes
        raise ValueError("no table of characters that can be read")

    def advance(self, glyph):
        return self.number("H", self.tables["hmtx"] + 4 * min(glyph, self.wide - 1))

    def outlines(self, glyph):
        """Closed lines of (x, y, whether it lies on the line)."""
        table = self.tables["loca"]
        if self.long:
            start, end = struct.unpack_from(">II", self.data, table + 4 * glyph)
        else:
            start, end = (2 * it for it in struct.unpack_from(">HH", self.data, table + 2 * glyph))
        if start == end:
            return []
        at = self.tables["glyf"] + start
        count = self.number("h", at)
        return self.compound(at + 10) if count < 0 else self.simple(at + 10, count)

    def compound(self, at):
        lines = []
        while True:
            flags, glyph = struct.unpack_from(">HH", self.data, at)
            at += 4
            if flags & 1:
                dx, dy = struct.unpack_from(">hh", self.data, at)
                at += 4
            else:
                dx, dy = struct.unpack_from(">bb", self.data, at)
                at += 2
            a, b, c, d = 1.0, 0.0, 0.0, 1.0
            part = lambda place: self.number("h", place) / 16384
            if flags & 8:
                a = d = part(at)
                at += 2
            elif flags & 0x40:
                a, d = part(at), part(at + 2)
                at += 4
            elif flags & 0x80:
                a, b, c, d = (part(at + 2 * it) for it in range(4))
                at += 8
            lines += [[(a * x + c * y + dx, b * x + d * y + dy, on) for x, y, on in line] for line in self.outlines(glyph)]
            if not flags & 0x20:
                return lines

    def simple(self, at, count):
        ends = struct.unpack_from(f">{count}H", self.data, at)
        at += 2 * count
        at += 2 + self.number("H", at)
        flags = []
        while len(flags) <= ends[-1]:
            flag = self.data[at]
            at += 1
            flags.append(flag)
            if flag & 8:
                flags += [flag] * self.data[at]
                at += 1
        both = []
        for short, same in ((2, 16), (4, 32)):
            value, row = 0, []
            for flag in flags:
                if flag & short:
                    value += self.data[at] if flag & same else -self.data[at]
                    at += 1
                elif not flag & same:
                    value += self.number("h", at)
                    at += 2
                row.append(value)
            both.append(row)
        places = [(x, y, flag & 1) for x, y, flag in zip(*both, flags)]
        return [places[start:end + 1] for start, end in zip([0] + [it + 1 for it in ends], ends)]


def flattened(line, steps):
    """The curves of a closed line as short straight ones."""
    whole = []
    for index, here in enumerate(line):
        after = line[(index + 1) % len(line)]
        whole.append(here)
        if not here[2] and not after[2]:
            whole.append(((here[0] + after[0]) / 2, (here[1] + after[1]) / 2, 1))
    first = next(index for index, it in enumerate(whole) if it[2])
    whole = whole[first:] + whole[:first]
    flat = []
    for index, (x, y, on) in enumerate(whole):
        if on:
            flat.append((x, y))
            continue
        (ax, ay, _), (bx, by, _) = whole[index - 1], whole[(index + 1) % len(whole)]
        for step in range(1, steps):
            t = step / steps
            u = 1 - t
            flat.append((u * u * ax + 2 * u * t * x + t * t * bx, u * u * ay + 2 * u * t * y + t * t * by))
    return [it for index, it in enumerate(flat) if abs(it[0] - flat[index - 1][0]) + abs(it[1] - flat[index - 1][1]) > 0.5]


def simpler(line, loose):
    """A closed line without the corners that hardly move it."""
    def between(from_, to):
        if to - from_ < 2:
            return []
        (ax, ay), (bx, by) = line[from_], line[to % len(line)]
        long = max(((bx - ax) ** 2 + (by - ay) ** 2) ** 0.5, 1e-6)
        away = lambda it: abs(turn((ax, ay), (bx, by), line[it])) / long
        far = max(range(from_ + 1, to), key=away)
        return between(from_, far) + [far] + between(far, to) if away(far) > loose else []
    half = max(range(len(line)), key=lambda it: (line[it][0] - line[0][0]) ** 2 + (line[it][1] - line[0][1]) ** 2)
    return [line[it] for it in [0] + between(0, half) + [half] + between(half, len(line))]


def area(line):
    return 0.5 * sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(line, line[1:] + line[:1]))


def holds(line, place):
    x, y = place
    inside = False
    for (ax, ay), (bx, by) in zip(line, line[1:] + line[:1]):
        if (ay > y) != (by > y) and x < ax + (y - ay) * (bx - ax) / (by - ay):
            inside = not inside
    return inside


def turn(a, b, c):
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])


def joined(outer, hole):
    """One line around both, with a cut from the hole to a corner of the outline that sees it."""
    start = max(range(len(hole)), key=lambda it: hole[it][0])
    mx, my = hole[start]
    best, corner = None, None
    for index, a in enumerate(outer):
        b = outer[(index + 1) % len(outer)]
        if a[1] <= my <= b[1] and a[1] != b[1]:
            x = a[0] + (my - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
            if x >= mx and (best is None or x < best):
                best = x
                corner = index if a[0] > b[0] else (index + 1) % len(outer)
    seen = outer[corner]
    # A corner inside of the triangle to there would be in the way.
    near = [(mx, my), (best, my), seen]
    if turn(*near) < 0:
        near.reverse()
    for index, it in enumerate(outer):
        before, after = outer[index - 1], outer[(index + 1) % len(outer)]
        if it != seen and turn(before, it, after) <= 0 and all(turn(near[k], near[(k + 1) % 3], it) >= 0 for k in range(3)):
            if (it[0] - mx) ** 2 + (it[1] - my) ** 2 < (seen[0] - mx) ** 2 + (seen[1] - my) ** 2:
                corner, seen = index, it
    return outer[:corner + 1] + hole[start:] + hole[:start + 1] + outer[corner:]


def triangles(line):
    """Cuts off one ear after the other. The line runs anticlockwise."""
    left = list(line)
    found = []
    while len(left) > 3:
        for index in range(len(left)):
            a, b, c = left[index - 1], left[index], left[(index + 1) % len(left)]
            if turn(a, b, c) <= 1e-6:
                continue
            corners = (a, b, c)
            if any(it not in corners and turn(a, b, it) >= 0 and turn(b, c, it) >= 0 and turn(c, a, it) >= 0 for it in left):
                continue
            found.append((a, b, c))
            del left[index]
            break
        else:
            # Only slivers are left.
            flat = min(range(len(left)), key=lambda it: abs(turn(left[it - 1], left[it], left[(it + 1) % len(left)])))
            del left[flat]
    if turn(*left) > 1e-6:
        found.append(tuple(left))
    return found


def drawn(font, letter, steps):
    return {"wide": round(font.advance(font.codes[ord(letter)]) * 1000 / font.em), **filled(font, font.codes[ord(letter)], steps)}


def filled(font, glyph, steps):
    lines = [simpler(flattened(line, steps), 0.0022 * font.em) for line in font.outlines(glyph)]
    lines = [line for line in lines if len(line) > 2]
    # Outlines run clockwise in these files, and holes the other way.
    outer = [line[::-1] for line in lines if area(line) < 0]
    holes = sorted((line[::-1] for line in lines if area(line) > 0), key=lambda it: -max(x for x, _ in it))
    faces = []
    for line in outer:
        around = [other for other in outer if other is not line and holds(other, line[0])]
        for hole in holes:
            inside = holds(line, hole[0]) and not any(holds(it, hole[0]) and area(it) < area(line) for it in outer if it is not line)
            if inside:
                line = joined(line, hole)
        assert len(around) < 2
        faces += triangles(line)
    scale = 1000 / font.em
    places, order = [], {}
    for face in faces:
        for x, y in face:
            place = (round(x * scale), round(y * scale))
            if place not in order:
                order[place] = len(places)
                places.append(place)
    corners = [order[(round(x * scale), round(y * scale))] for face in faces for x, y in face]
    return {"places": [n for it in places for n in it], "faces": corners}


def written(font, wide, glyphs, steps):
    """Several glyphs as if they were one letter."""
    scale, places, faces = 1000 / font.em, [], []
    for glyph, along in glyphs:
        it = filled(font, glyph, steps)
        first = len(places) // 2
        places += [n + round(along * scale) * (1 - index % 2) for index, n in enumerate(it["places"])]
        faces += [first + corner for corner in it["faces"]]
    return {"wide": round(wide * scale), "places": places, "faces": faces}


def main():
    made = {}
    for name, (file, steps) in FACES.items():
        font = Font(FONTS / f"{file}.ttf")
        made[name] = {letter: drawn(font, letter, steps) for letter in LETTERS if ord(letter) in font.codes}
        made[name][" "] = {"wide": round(1000 * font.advance(font.codes[32]) / font.em), "places": [], "faces": []}
        count = sum(len(it["faces"]) // 3 for it in made[name].values())
        print(f"{name}: {len(made[name])} letters, {count} triangles")
    for name, (file, steps, lines) in LINES.items():
        font = Font(Path(file))
        made[name] = {letter: written(font, wide, glyphs, steps) for letter, (wide, glyphs) in lines.items()}
        print(f"{name}: {len(made[name])} lines, {sum(len(it['faces']) // 3 for it in made[name].values())} triangles")
    path = ROOT / "assets" / "town" / "letters.json"
    path.write_text(json.dumps(made, separators=(",", ":"), ensure_ascii=False, sort_keys=True) + "\n")
    print(path, path.stat().st_size // 1024, "kB")


if __name__ == "__main__":
    main()
