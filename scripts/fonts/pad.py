"""Makes the signs that stand on the buttons of a controller, for the hints in Play.

    /usr/bin/python3 scripts/fonts/pad.py crates/app/fonts

Letters are not among them: A, LB and L2 come from TeX Gyre Heros, behind which pad.ttf stands. The signs
are at U+E900 and after it, where no language has its letters and TeX Gyre Heros none of its own, and
crates/app/src/play/pad/caps.rs knows which one is where. Each of them is as wide as a capital, so that its
cap is as wide as it is high. Only a stick is wider, as it stands beside a letter.

All of it is drawn here. Nothing comes from another font, nor from the maker of a controller.
"""

import math
import sys
from pathlib import Path

from ruso import box, shape, write

# Where the middle of a cap is, and how wide the pen goes on.
MIDDLE = 352
WIDE = 667
X = WIDE / 2
# How far a sign reaches from there, and how thick its lines are, before it is made so much larger: it may
# stand out into the edges of its cap.
REACH = 318
THICK = 92
LARGER = 1.27


def round_line(points, hole=False):
    """A closed line that bends at every point of `points`, which lie between its corners."""
    places = [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) for a, b in zip(points, points[1:] + points[:1])]
    line = []
    for bend, place in zip(points, places):
        line += [(round(bend[0]), round(bend[1]), False), (round(place[0]), round(place[1]), True)]
    area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))
    # What is filled goes around like the hands of a clock, and a hole the other way.
    return line[::-1] if (area > 0) != hole else line


def disc(x, y, radius, hole=False):
    count = 12
    far = radius / math.cos(math.pi / count)
    around = [(x + far * math.cos(2 * math.pi * i / count), y + far * math.sin(2 * math.pi * i / count)) for i in range(count)]
    return round_line(around, hole)


def ring(x, y, radius, thick):
    return [disc(x, y, radius), disc(x, y, radius - thick, hole=True)]


def bar(ax, ay, bx, by, thick, r=0):
    """A straight piece from one place to another one."""
    dx, dy = bx - ax, by - ay
    length = math.hypot(dx, dy)
    sx, sy = -dy / length * thick / 2, dx / length * thick / 2
    return shape([(ax + sx, ay + sy, r), (bx + sx, by + sy, r), (bx - sx, by - sy, r), (ax - sx, ay - sy, r)])


def cross():
    far = 0.80 * REACH
    return [bar(X - far, MIDDLE - far, X + far, MIDDLE + far, THICK, 14), bar(X - far, MIDDLE + far, X + far, MIDDLE - far, THICK, 14)]


def circle():
    return ring(X, MIDDLE, 0.94 * REACH, THICK)


def square():
    far = 0.80 * REACH
    inner = far - THICK
    return [box(X - far, MIDDLE - far, X + far, MIDDLE + far, 22), box(X - inner, MIDDLE - inner, X + inner, MIDDLE + inner, 0, hole=True)]


def triangle():
    # Its middle is lower than half of its height, as the eye sees it.
    def corners(radius):
        return [(X + radius * math.cos(math.radians(a)), MIDDLE - 38 + radius * math.sin(math.radians(a))) for a in (90, 210, 330)]
    far = 1.13 * REACH
    return [shape([(*it, 26) for it in corners(far)]), shape(corners(far - 2 * THICK), hole=True)]


def cross_pad(arms):
    """The four arms of a directional pad as one line around them, of which those in `arms` are filled."""
    far, half, thin = 372, 128, 54
    m, h = MIDDLE, half
    outline = [(X - h, m + far), (X + h, m + far), (X + h, m + h), (X + far, m + h), (X + far, m - h), (X + h, m - h),
               (X + h, m - far), (X - h, m - far), (X - h, m - h), (X - far, m - h), (X - far, m + h), (X - h, m + h)]
    i, f = h - thin, far - thin
    inside = [(X - i, m + f), (X + i, m + f), (X + i, m + i), (X + f, m + i), (X + f, m - i), (X + i, m - i),
              (X + i, m - f), (X - i, m - f), (X - i, m - i), (X - f, m - i), (X - f, m + i), (X - i, m + i)]
    # How round a corner is: those at the ends of the arms.
    ends = {0, 1, 3, 4, 6, 7, 9, 10}
    lines = [shape([(*p, 34 if n in ends else 0) for n, p in enumerate(outline)]), shape(inside, hole=True)]
    e, near = i + 1, h - 14
    filled = {
        'up': (X - e, m + near, X + e, m + f + 1),
        'down': (X - e, m - f - 1, X + e, m - near),
        'left': (X - f - 1, m - e, X - near, m + e),
        'right': (X + near, m - e, X + f + 1, m + e),
    }
    return lines + [box(*filled[it]) for it in arms]


def menu():
    far = 268
    return [box(X - far, MIDDLE + y - 40, X + far, MIDDLE + y + 40, 20) for y in (186, 0, -186)]


def view():
    """Two windows, one in front of the other one."""
    side, thin = 372, 66
    x0, y0 = X - 268, MIDDLE - 268
    front = (x0, y0, x0 + side, y0 + side)
    back = (x0 + 164, y0 + 164, x0 + 164 + side, y0 + 164 + side)
    return [
        box(*front, 26), box(front[0] + thin, front[1] + thin, front[2] - thin, front[3] - thin, 0, hole=True),
        # Of the one behind only the corner that looks out.
        shape([(back[0], front[3] + 44), (back[0], back[3], 26), (back[2], back[3], 26), (back[2], back[1], 26), (front[2] + 44, back[1]),
               (front[2] + 44, back[1] + thin), (back[2] - thin, back[1] + thin), (back[2] - thin, back[3] - thin),
               (back[0] + thin, back[3] - thin), (back[0] + thin, front[3] + 44)]),
    ]


def create():
    """Three rays that fly apart."""
    foot = MIDDLE - 170
    return [
        bar(X, foot + 40, X, foot + 400, 82, 30),
        bar(X - 150, foot, X - 292, foot + 300, 82, 30),
        bar(X + 150, foot, X + 292, foot + 300, 82, 30),
    ]


def stick():
    """A stick from above, in the ring around it."""
    return ring(X, MIDDLE, 366, 58) + [disc(X, MIDDLE, 196)]


def larger(lines):
    return [[(round(X + LARGER * (x - X)), round(MIDDLE + LARGER * (y - MIDDLE)), on) for x, y, on in line] for line in lines]


SIGNS = [
    cross(), circle(), square(), triangle(),
    cross_pad([]), cross_pad(['up']), cross_pad(['down']), cross_pad(['left']), cross_pad(['right']),
    cross_pad(['up', 'down']), cross_pad(['left', 'right']),
    menu(), view(), create(), stick(),
]


def main(folder):
    letters = {0xE900 + number: (WIDE, larger(lines)) for number, lines in enumerate(SIGNS)}
    # Beside a letter it needs room of its own.
    wide = round(2 * LARGER * 366 + 70)
    letters[0xE90E] = (wide, [[(x + (wide - WIDE) // 2 + 20, y, on) for x, y, on in line] for line in larger(stick())])
    # It is as high as the bold letters beside it.
    write(Path(folder) / 'pad.ttf', 'Pad', 'Bold', letters, 1125, -307, 700)


if __name__ == '__main__':
    main(sys.argv[1])
