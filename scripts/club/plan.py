"""The night club, room by room. Seen from the street: x to the right, y inwards, z up, in
metres from the middle of the front of the plot, which is 28 m wide and 44 m deep.

Whoever comes in from the street goes through a small gate into a garden, over a bridge
and into the bar hall. From there it goes on to a lounge below paper umbrellas, a hall
with stairs, and the dance hall. Upstairs are a gallery around the dance hall, a cinema,
a bar in red velvet and a terrace on the roof, one after the other in a ring."""

import math
import random

import numpy as np

import pieces as p
from kit import TAU, arch, vec
from pieces import AMBER, BLUE, CANDLE, COOL, GREEN, PINK, RED, WARM, WHITE, Rooms
from props import sits

# How high the floors are, and the ceiling between them.
IN, UNDER, UP, EAVES = 0.30, 4.30, 4.70, 8.40
LEFT, RIGHT, FRONT, BACK = -13.5, 13.5, 15.0, 42.5
# From where each room is seen in what mirrors it, and the box that its walls make, for
# the street, the garden, the bar and so on: see `Rooms`.
VIEWS = [
    dict(eye=(0.0, -3.5, 1.7), low=(-16.0, -14.0, 0.0), high=(16.0, 0.3, 11.0)),
    dict(eye=(0.0, 7.6, 1.9), low=(-13.7, 0.8, -0.3), high=(13.7, 15.0, 9.0)),
    dict(eye=(-4.6, 20.7, 1.75), low=(-13.3, 15.0, 0.3), high=(-0.4, 26.1, 4.3)),
    dict(eye=(6.5, 20.7, 1.75), low=(-0.2, 15.0, 0.3), high=(13.3, 26.1, 4.3)),
    dict(eye=(9.2, 31.2, 1.75), low=(6.9, 26.3, 0.3), high=(13.3, 37.4, 4.3)),
    dict(eye=(-3.0, 33.2, 2.3), low=(-13.3, 26.4, 0.3), high=(6.6, 42.3, 9.5)),
    dict(eye=(10.0, 39.9, 1.75), low=(6.9, 37.6, 0.3), high=(13.3, 42.3, 4.3)),
    dict(eye=(10.0, 33.0, 6.2), low=(6.9, 26.4, 4.7), high=(13.3, 42.3, 9.0)),
    dict(eye=(6.5, 20.9, 6.4), low=(-0.2, 15.2, 4.7), high=(13.3, 26.1, 9.0)),
    dict(eye=(-5.6, 20.3, 6.4), low=(-13.3, 15.2, 4.7), high=(-0.4, 26.1, 14.0)),
    dict(eye=(0.0, 7.6, 1.9), low=(-13.7, 0.8, -0.3), high=(13.7, 15.0, 9.0)),
]
# The middle of the walls between the rooms.
MID, DEEP, SIDE = -0.30, 26.20, 6.70
RIDGE_X, RIDGE_HIGH = 6.75, 11.2
RIDGE_Y, HALL_HIGH = 34.35, 13.0
SLAB = 0.40
# The walls below the roofs end here: above the edge of the ceilings, below the shingles.
HEAD = EAVES + 0.13

PLASTER = (0.42, 0.38, 0.31)
BRICK = (0.30, 0.17, 0.12)
DARK = (0.10, 0.07, 0.05)


# How many times stronger than written below the lamps of each room are.
BRIGHTER = {Rooms.STREET: 1.7, Rooms.GARDEN: 2.0, Rooms.BAR: 2.3, Rooms.LOUNGE: 2.4, Rooms.STAIRS: 3.2, Rooms.HALL: 3.0,
            Rooms.MIRRORS: 1.8, Rooms.CINEMA: 1.5, Rooms.VELVET: 2.2, Rooms.ROOF: 2.0}


def club(kit, props):
    kit.heap.brighter = BRIGHTER
    shell(kit)
    roofs(kit)
    street(kit, props)
    garden(kit, props)
    bar_hall(kit, props)
    lounge(kit, props)
    stair_hall(kit, props)
    dance_hall(kit, props)
    mirror_room(kit, props)
    cinema(kit, props)
    velvet_bar(kit, props)
    roof_terrace(kit, props)


def shell(kit):
    """Walls, floors and ceilings of the house."""
    R = Rooms
    h = IN
    w = p.wall
    # The front, with doors to the bar hall and the lounge.
    w(kit, (LEFT, FRONT + 0.15), (MID, FRONT + 0.15), 0, UP, "brick_plaster", "brick",
      [(8.6, h, 10.8, h + 2.75), (1.6, h + 0.9, 3.3, h + 2.7), (5.0, h + 0.9, 6.7, h + 2.7)], rooms=(R.GARDEN, R.BAR), reveal="brick", colour=BRICK, finer=(1, 1.5))
    w(kit, (MID, FRONT + 0.15), (RIGHT, FRONT + 0.15), 0, UP, "brick_plaster", "blue",
      [(3.0, h, 4.7, h + 2.7), (7.0, h, 8.7, h + 2.7), (11.0, h + 0.8, 12.5, h + 2.7)], rooms=(R.GARDEN, R.LOUNGE), reveal="brick", colour=BRICK, finer=(1, 1.5))
    # The sides and the back.
    w(kit, (LEFT + 0.15, DEEP), (LEFT + 0.15, FRONT), 0, UP, "mossy_plaster", "brick", rooms=(R.SHELL, R.BAR), colour=PLASTER, finer=(0.3, 1.5))
    w(kit, (RIGHT - 0.15, FRONT), (RIGHT - 0.15, DEEP), 0, UP, "mossy_plaster", "blue", rooms=(R.SHELL, R.LOUNGE), colour=PLASTER, finer=(0.3, 1.5))
    w(kit, (LEFT + 0.15, BACK), (LEFT + 0.15, DEEP), 0, HEAD, "mossy_plaster", "brick", rooms=(R.SHELL, R.HALL), colour=PLASTER, finer=(0.3, 1.2))
    w(kit, (RIGHT - 0.15, DEEP), (RIGHT - 0.15, BACK), 0, UNDER + SLAB, "mossy_plaster", "old_plaster", rooms=(R.SHELL, R.STAIRS), colour=PLASTER, finer=(0.3, 1.2))
    w(kit, (SIDE, BACK - 0.15), (LEFT, BACK - 0.15), 0, HEAD, "mossy_plaster", "brick", rooms=(R.SHELL, R.HALL), colour=PLASTER, finer=(0.3, 1.2))
    w(kit, (RIGHT, BACK - 0.15), (SIDE, BACK - 0.15), 0, UP, "mossy_plaster", "star_tiles", rooms=(R.SHELL, R.MIRRORS), colour=PLASTER, finer=(0.3, 1.2))
    # Between the bar hall and the lounge: two arches.
    w(kit, (MID, DEEP - 0.2), (MID, FRONT + 0.3), 0, UNDER, "brick", "blue",
      [arch(1.5, 3.7, h + 2.2, h + 3.2, low=h), arch(6.3, 8.5, h + 2.2, h + 3.2, low=h)], 0.4, (R.BAR, R.LOUNGE), "brick", colour=BRICK, finer=(1.5, 1.5))
    # Between the front rooms and the hall behind.
    w(kit, (LEFT, DEEP), (MID, DEEP), 0, UNDER + SLAB, "brick", "brick", [arch(4.0, 7.2, h + 2.3, h + 3.3, low=h)], 0.4, (R.BAR, R.HALL), "brick", colour=BRICK, finer=(1.5, 1.2))
    w(kit, (MID, DEEP), (SIDE, DEEP), 0, UNDER + SLAB, "blue", "brick", (), 0.4, (R.LOUNGE, R.HALL), "brick", colour=BRICK, finer=(1.5, 1.2))
    w(kit, (SIDE, DEEP), (RIGHT, DEEP), 0, UNDER + SLAB, "blue", "old_plaster", [arch(1.7, 4.3, h + 2.2, h + 3.1, low=h)], 0.4, (R.LOUNGE, R.STAIRS), "brick", colour=PLASTER, finer=(1.5, 1.2))
    # Between the dance hall and the stairs.
    w(kit, (SIDE, 37.4), (SIDE, DEEP + 0.2), 0, UP, "brick", "old_plaster", [arch(5.8, 8.4, h + 2.2, h + 3.2, low=h)], 0.4, (R.HALL, R.STAIRS), "brick", colour=BRICK, finer=(1.2, 1.2))
    w(kit, (SIDE, BACK - 0.3), (SIDE, 37.4), 0, UP, "brick", "star_tiles", (), 0.4, (R.HALL, R.MIRRORS), "brick", colour=BRICK, finer=(1.2, 1.2))
    w(kit, (SIDE + 0.2, 37.5), (RIGHT - 0.3, 37.5), h, UNDER, "old_plaster", "star_tiles", [(0.5, 0, 1.8, 2.3)], 0.2, (R.STAIRS, R.MIRRORS), "beam", colour=PLASTER, finer=(1.2, 1.2))
    # Upstairs.
    w(kit, (MID, FRONT + 0.15), (RIGHT, FRONT + 0.15), UP, HEAD, "brick_plaster", "red",
      [(1.4, 1.0, 2.8, 2.8), (6.3, 0.6, 7.9, 2.9), (11.2, 1.0, 12.6, 2.8)], rooms=(R.GARDEN, R.VELVET), reveal="beam", colour=BRICK, finer=(0.8, 1.2))
    w(kit, (RIGHT - 0.15, FRONT), (RIGHT - 0.15, DEEP), UP, HEAD, "mossy_plaster", "red", rooms=(R.SHELL, R.VELVET), colour=PLASTER, finer=(0.3, 1.2))
    w(kit, (MID, DEEP), (MID, FRONT + 0.3), UP, HEAD, "brick_plaster", "red", [(5.0, 0.02, 6.8, 2.5)], 0.4, (R.ROOF, R.VELVET), "beam", colour=BRICK, finer=(1, 1.2))
    w(kit, (LEFT, DEEP), (MID, DEEP), UP, HEAD, "brick_plaster", "brick", [(5.6, 0.02, 7.4, 2.5)], 0.4, (R.ROOF, R.HALL), "beam", colour=BRICK, finer=(1, 1), lower=0.10)
    w(kit, (MID, DEEP), (SIDE, DEEP), UP, HEAD, "red", "brick", (), 0.4, (R.VELVET, R.HALL), "brick", colour=BRICK, finer=(1.2, 1))
    w(kit, (SIDE, DEEP), (RIGHT, DEEP), UP, HEAD, "red", "old_plaster", [(1.9, 0.02, 3.7, 2.5)], 0.4, (R.VELVET, R.CINEMA), "beam", colour=PLASTER, finer=(1.2, 1.2))
    w(kit, (SIDE, BACK - 0.3), (SIDE, DEEP + 0.2), UP, HEAD, "brick", "old_plaster", [(13.7, 0.02, 15.3, 2.5)], 0.4, (R.HALL, R.CINEMA), "beam", colour=BRICK, finer=(1, 1.2))
    w(kit, (RIGHT - 0.15, DEEP), (RIGHT - 0.15, BACK), UP, HEAD, "mossy_plaster", "old_plaster", rooms=(R.SHELL, R.CINEMA), colour=PLASTER, finer=(0.3, 1.2))
    w(kit, (RIGHT, BACK - 0.15), (SIDE, BACK - 0.15), UP, HEAD, "mossy_plaster", "red", rooms=(R.SHELL, R.CINEMA), colour=PLASTER, finer=(0.3, 1.2))

    # Floors of the ground floor.
    kit.heap.room = R.BAR
    p.floor(kit, LEFT + 0.3, FRONT + 0.3, MID - 0.2, DEEP - 0.2, h, "herringbone", finer=1.6)
    kit.heap.room = R.LOUNGE
    p.floor(kit, MID + 0.2, FRONT + 0.3, RIGHT - 0.3, DEEP - 0.2, h, "brick_floor", [(3.4, 18.0, 10.4, 23.4)], finer=1.6)
    p.floor(kit, 3.4, 18.0, 10.4, 23.4, h, "dance_floor", finer=1.6)
    kit.heap.room = R.STAIRS
    p.floor(kit, SIDE + 0.2, DEEP + 0.2, RIGHT - 0.3, 37.4, h, "octagons", finer=1.3)
    kit.heap.room = R.MIRRORS
    p.floor(kit, SIDE + 0.2, 37.6, RIGHT - 0.3, BACK - 0.3, h, "checker", finer=1.3)
    kit.heap.room = R.HALL
    p.floor(kit, LEFT + 0.3, DEEP + 0.2, SIDE - 0.2, BACK - 0.3, h, "dance_floor", finer=1.4)
    kit.solid((LEFT, FRONT, -0.6), (RIGHT, BACK, h), DARK)
    # Doorsteps between the rooms.
    for x0, y0, x1, y1 in ((-4.9, FRONT, -2.7, FRONT + 0.3), (2.7, FRONT, 4.4, FRONT + 0.3), (6.7, FRONT, 8.4, FRONT + 0.3), (MID - 0.2, 17.5, MID + 0.2, 19.7), (MID - 0.2, 22.3, MID + 0.2, 24.5),
                           (-9.5, DEEP - 0.2, -6.3, DEEP + 0.2), (8.4, DEEP - 0.2, 11.0, DEEP + 0.2), (SIDE - 0.2, 29.0, SIDE + 0.2, 31.6), (7.4, 37.4, 8.7, 37.6)):
        kit.heap.room = R.BAR if x1 < 0 and y1 < 27 else R.LOUNGE if y1 < 27 else R.STAIRS
        kit.quad([(x0, y0, h + 0.004), (x1, y0, h + 0.004), (x1, y1, h + 0.004), (x0, y1, h + 0.004)], "terracotta", (0.7, 0.6, 0.55), fine=0.5)

    # Ceilings, and the floors on them.
    kit.heap.room = R.BAR
    p.ceiling(kit, LEFT + 0.3, FRONT + 0.3, MID - 0.2, DEEP - 0.2, UNDER, "ceiling", spin=True)
    kit.heap.room = R.LOUNGE
    p.ceiling(kit, MID + 0.2, FRONT + 0.3, RIGHT - 0.3, DEEP - 0.2, UNDER, "red_iron")
    kit.heap.room = R.STAIRS
    well = (11.65, DEEP + 0.2, RIGHT - 0.3, 34.2)
    p.gate(kit, (R.STAIRS, R.CINEMA), [(well[0], well[1], UP), (well[2], well[1], UP), (well[2], well[3], UP), (well[0], well[3], UP)])
    # Each reaches to the middle of its walls. The roof terrace is outside.
    for room, low, high in ((R.BAR, (LEFT, FRONT, 0), (MID, DEEP, UP)), (R.LOUNGE, (MID, FRONT, 0), (RIGHT, DEEP, UP)), (R.STAIRS, (SIDE, DEEP, 0), (RIGHT, 37.5, UP)),
                            (R.MIRRORS, (SIDE, 37.5, 0), (RIGHT, BACK, UP)), (R.HALL, (LEFT, DEEP, 0), (SIDE, BACK, HALL_HIGH)), (R.CINEMA, (SIDE, DEEP, UP), (RIGHT, BACK, RIDGE_HIGH)),
                            (R.VELVET, (MID, FRONT, UP), (RIGHT, DEEP, RIDGE_HIGH))):
        kit.heap.spaces.append(dict(room=room, low=list(low), high=list(high)))
    p.ceiling(kit, SIDE + 0.2, DEEP + 0.2, RIGHT - 0.3, 37.4, UNDER, "tin_red", [well])
    kit.heap.room = R.MIRRORS
    p.ceiling(kit, SIDE + 0.2, 37.6, RIGHT - 0.3, BACK - 0.3, UNDER, "tin")
    kit.heap.room = R.CINEMA
    p.floor(kit, SIDE + 0.2, DEEP + 0.2, RIGHT - 0.3, BACK - 0.3, UP, "dark_floor", [well], finer=1.2, thick=SLAB, colour=DARK)
    kit.heap.room = R.VELVET
    p.floor(kit, MID + 0.2, FRONT + 0.3, RIGHT - 0.3, DEEP - 0.2, UP, "dark_floor", finer=1.3, thick=SLAB, colour=DARK)
    # The edge of the hole that the stairs come up through.
    kit.heap.room = R.STAIRS
    kit.quad([(11.65, 34.2, UNDER), (11.65, DEEP + 0.2, UNDER), (11.65, DEEP + 0.2, UP), (11.65, 34.2, UP)][::-1], "beam", fine=0.8)
    kit.quad([(11.65, 34.2, UNDER), (RIGHT - 0.3, 34.2, UNDER), (RIGHT - 0.3, 34.2, UP), (11.65, 34.2, UP)], "beam", fine=0.8)
    for x0, y0, x1, y1, room in ((-7.9, DEEP - 0.2, -6.1, DEEP + 0.2, R.HALL), (8.6, DEEP - 0.2, 10.4, DEEP + 0.2, R.CINEMA), (SIDE - 0.2, 26.9, SIDE + 0.2, 28.5, R.CINEMA), (MID - 0.2, 19.4, MID + 0.2, 21.2, R.VELVET)):
        kit.heap.room = room
        kit.quad([(x0, y0, UP + 0.012), (x1, y0, UP + 0.012), (x1, y1, UP + 0.012), (x0, y1, UP + 0.012)], "beam", fine=0.5)

    # The gallery around the dance hall.
    kit.heap.room = R.HALL
    p.floor(kit, LEFT + 0.3, DEEP + 0.2, SIDE - 0.2, 28.8, UP, "dark_floor", thick=0.3, colour=DARK)
    p.floor(kit, LEFT + 0.3, 28.8, -10.8, BACK - 0.3, UP, "dark_floor", thick=0.3, colour=DARK)
    p.ceiling(kit, LEFT + 0.3, DEEP + 0.2, SIDE - 0.2, 28.8, UP - 0.3, "tin")
    p.ceiling(kit, LEFT + 0.3, 28.8, -10.8, BACK - 0.3, UP - 0.3, "tin")
    kit.box((-10.8, 28.8, UP - 0.34), (SIDE - 0.2, 28.92, UP + 0.02), "beam", bevel=0.01, fine=0.8, skip="s", spin=True)
    kit.box((-10.92, 28.8, UP - 0.34), (-10.8, BACK - 0.3, UP + 0.02), "beam", bevel=0.01, fine=0.8, skip="w", spin=True)


def slope(kit, a, b, c, d, material, room, colour=None, thick=0.12, tint=(1, 1, 1), finer=1.0, spin=False, shift=(0, 0)):
    """A flat piece of a roof, its corners counted against the clock seen from its front:
    along its foot from `a` to `b` and up to `c` and `d`."""
    a, b, c, d = (np.asarray(it, float) for it in (a, b, c, d))
    u = (b - a) / np.linalg.norm(b - a)
    n = np.cross(b - a, d - a)
    n /= np.linalg.norm(n)
    v = np.cross(n, u)
    flat = [((q - a) @ u, (q - a) @ v) for q in (a, b, c, d)]
    kit.heap.room = room
    long, high = max(it[0] for it in flat), max(it[1] for it in flat)
    kit.patch(a, u, v, long, high, material, tint=tint, finer=finer, outline=[flat], spin=spin, shift=shift)
    if colour:
        kit.heap.solids.append(dict(kind="roof", places=[(q - n * o).tolist() for o in (0.0, thick) for q in (a, b, c, d)], colour=colour, look="tiles", soft=False,
                                    at=kit.at.tolist(), turn=kit.rotation.tolist(), scale=kit.scale))


def roofs(kit):
    """Steep roofs of wooden shingles, and what they look like from below."""
    R = Rooms
    out, over = 0.55, 0.16
    grey = (0.20, 0.17, 0.14)
    # The dance hall: its ridge runs from left to right.
    steep = (HALL_HIGH - EAVES) / (RIDGE_Y - DEEP)
    y0, z0 = DEEP - out, EAVES - out * steep
    y1 = BACK + out
    left, right = LEFT - 0.35, SIDE + 0.25

    def front(x, y):
        return x, y, EAVES + (y - DEEP) * steep + over

    def back(x, y):
        return x, y, EAVES + (BACK - y) * steep + over

    # Its eaves end where the wing stands, whose rooms are right below. It is as wide as its
    # gable only above the ridge of the wing: from there on, and from there back.
    edge = SIDE + 0.15
    meets = DEEP + (RIDGE_HIGH - EAVES) / steep
    leaves = DEEP + BACK - meets
    along = math.hypot(1.0, steep)
    for a, b, foot in ((left, MID, y0), (MID, edge, DEEP - 0.1), (edge, right, meets - 0.05)):
        slope(kit, front(a, foot), front(b, foot), front(b, RIDGE_Y), front(a, RIDGE_Y), "shingles", R.ROOF, grey, finer=0.8, shift=(a - left, (foot - y0) * along))
    for a, b, foot in ((left, edge, y1), (edge, right, leaves + 0.05)):
        slope(kit, back(b, foot), back(a, foot), back(a, RIDGE_Y), back(b, RIDGE_Y), "shingles", R.SHELL, grey, finer=0.3, shift=(right - b, (y1 - foot) * along))
    ly0, ly1 = DEEP + 0.2, BACK - 0.3
    lz = EAVES + 0.2 * steep
    slope(kit, (SIDE - 0.2, ly0, lz), (LEFT + 0.3, ly0, lz), (LEFT + 0.3, RIDGE_Y, HALL_HIGH), (SIDE - 0.2, RIDGE_Y, HALL_HIGH), "peeling", R.HALL)
    slope(kit, (LEFT + 0.3, ly1, lz), (SIDE - 0.2, ly1, lz), (SIDE - 0.2, RIDGE_Y, HALL_HIGH), (LEFT + 0.3, RIDGE_Y, HALL_HIGH), "peeling", R.HALL)
    # Its gables, outside and inside.
    for x, way, room, inner in ((LEFT, -1, R.SHELL, "brick"), (SIDE + 0.2, 1, R.SHELL, "brick")):
        z = HEAD
        gable(kit, x, way, DEEP, BACK, z, "worn", room)
        gable(kit, x - way * (0.3 if way < 0 else 0.4), -way, DEEP, BACK, z, inner, R.HALL)
        kit.heap.solids.append(dict(kind="roof", places=[[x - way * o, *at] for o in (0.0, 0.3) for at in ((DEEP, z), (BACK, z), (RIDGE_Y, HALL_HIGH), (RIDGE_Y, HALL_HIGH))], colour=PLASTER, look="plaster", soft=False,
                                    at=kit.at.tolist(), turn=kit.rotation.tolist(), scale=kit.scale))
    # The ridge and the edges.
    kit.heap.room = R.ROOF
    kit.beam((left, RIDGE_Y, HALL_HIGH + over + 0.03), (right, RIDGE_Y, HALL_HIGH + over + 0.03), 0.30, 0.10, "rust", bevel=0.02)
    kit.beam((left, y0, z0 + over - 0.09), (MID, y0, z0 + over - 0.09), 0.05, 0.22, "timber")
    for x, a, b in ((left, y0, y1), (right, meets - 0.05, leaves + 0.05)):
        kit.beam(np.array(front(x, a)) - (0, 0, 0.06), (x, RIDGE_Y, HALL_HIGH + over - 0.06), 0.05, 0.24, "timber")
        kit.heap.room = R.SHELL
        kit.beam(np.array(back(x, b)) - (0, 0, 0.06), (x, RIDGE_Y, HALL_HIGH + over - 0.06), 0.05, 0.24, "timber")
        kit.heap.room = R.ROOF
    k = LEFT + 0.2
    while k < MID - 0.3:
        kit.beam((k, y0 + 0.02, z0 + over - 0.13), (k, DEEP - 0.18, EAVES + over - 0.02), 0.08, 0.12, "beam")
        k += 0.9

    # The wing on the right: its ridge runs from the street inwards.
    rise = (RIDGE_HIGH - EAVES) / (RIDGE_X - MID)
    f = FRONT - 0.6
    x0, x1, e = MID - 0.75, RIGHT + 0.6, 0.55 * rise
    # It ends in the slope of the other roof, a little below its shingles.
    slope(kit, (x0, DEEP - e / steep + 0.12, EAVES - e + over), (x0, f, EAVES - e + over), (RIDGE_X, f, RIDGE_HIGH + over), (RIDGE_X, meets + 0.12, RIDGE_HIGH + over), "shingles", R.ROOF, grey, finer=0.8)
    slope(kit, (x1, f, EAVES - e + over), (x1, BACK + 0.4, EAVES - e + over), (RIDGE_X, BACK + 0.4, RIDGE_HIGH + over), (RIDGE_X, f, RIDGE_HIGH + over), "shingles", R.SHELL, grey, finer=0.3)
    inner = 0.2 * rise
    slope(kit, (MID + 0.2, FRONT + 0.3, EAVES + inner), (MID + 0.2, DEEP - 0.2, EAVES + inner), (RIDGE_X, DEEP - 0.2, RIDGE_HIGH), (RIDGE_X, FRONT + 0.3, RIDGE_HIGH), "ceiling", R.VELVET, tint=(1.0, 0.6, 0.5))
    slope(kit, (RIGHT - 0.3, DEEP - 0.2, EAVES + inner), (RIGHT - 0.3, FRONT + 0.3, EAVES + inner), (RIDGE_X, FRONT + 0.3, RIDGE_HIGH), (RIDGE_X, DEEP - 0.2, RIDGE_HIGH), "ceiling", R.VELVET, tint=(1.0, 0.6, 0.5))
    slope(kit, (RIGHT - 0.3, BACK - 0.3, EAVES + inner), (RIGHT - 0.3, DEEP + 0.2, EAVES + inner), (SIDE + 0.2, DEEP + 0.2, RIDGE_HIGH), (SIDE + 0.2, BACK - 0.3, RIDGE_HIGH), "ceiling", R.CINEMA)
    # Gables of the wing: to the street, between its rooms, and at the back.
    z = HEAD
    for y, way, room, material, thick in ((FRONT, -1, R.GARDEN, "worn", 0.3), (FRONT + 0.3, 1, R.VELVET, "red", 0), (DEEP - 0.2, -1, R.VELVET, "red", 0)):
        kit.heap.room = room
        points = [(MID, z), (RIGHT, z), (RIDGE_X, RIDGE_HIGH + 0.05)]
        if way > 0:
            points = [(RIGHT, z), (MID, z), (RIDGE_X, RIDGE_HIGH + 0.05)]
        a = np.array((points[0][0], y, z))
        u = np.array((1.0 if way < 0 else -1.0, 0, 0))
        kit.patch(a, u, (0, 0, 1), RIGHT - MID, RIDGE_HIGH + 0.05 - z, material, outline=[[(0, 0), (RIGHT - MID, 0), (abs(RIDGE_X - points[0][0]), RIDGE_HIGH + 0.05 - z)]])
        if thick:
            kit.heap.solids.append(dict(kind="roof", places=[[at[0], y + o, at[1]] for o in (0.0, thick) for at in (*points, points[2])], colour=PLASTER, look="plaster", soft=False,
                                        at=kit.at.tolist(), turn=kit.rotation.tolist(), scale=kit.scale))
    for y, way, room, material in ((DEEP + 0.2, 1, R.CINEMA, "old_plaster"), (BACK - 0.3, -1, R.CINEMA, "red"), (BACK, 1, R.SHELL, "worn")):
        kit.heap.room = room
        wide = RIGHT - SIDE
        if way < 0:
            kit.patch((SIDE, y, z), (1, 0, 0), (0, 0, 1), wide, RIDGE_HIGH - z, material, outline=[[(0, 0), (wide, 0), (0, RIDGE_HIGH + 0.05 - z)]])
        else:
            kit.patch((RIGHT, y, z), (-1, 0, 0), (0, 0, 1), wide, RIDGE_HIGH - z, material, outline=[[(0, 0), (wide, 0), (wide, RIDGE_HIGH + 0.05 - z)]])
    # The inner side of the hall's gable, above the cinema.
    kit.heap.room = R.CINEMA
    kit.patch((SIDE + 0.21, DEEP + 0.2, HEAD - 0.01), (0, 1, 0), (0, 0, 1), BACK - 0.5 - DEEP, RIDGE_HIGH + 0.05 - HEAD, "old_plaster")
    kit.heap.room = R.ROOF
    kit.beam((RIDGE_X, f, RIDGE_HIGH + over + 0.03), (RIDGE_X, meets + 0.05, RIDGE_HIGH + over + 0.03), 0.30, 0.10, "rust", bevel=0.02)
    kit.beam((x0, f, EAVES - e + over - 0.09), (x0, DEEP - 0.5, EAVES - e + over - 0.09), 0.05, 0.22, "timber")
    kit.heap.room = R.GARDEN
    for x in (x0, x1):
        kit.beam((x, f, EAVES - e + over - 0.07), (RIDGE_X, f, RIDGE_HIGH + over - 0.07), 0.05, 0.26, "timber")


def gable(kit, x, way, y0, y1, z, material, room):
    """The triangle below the roof of the hall, on its left or right end."""
    kit.heap.room = room
    long, high = y1 - y0, HALL_HIGH - z + 0.05
    if way < 0:
        kit.patch((x, y1, z), (0, -1, 0), (0, 0, 1), long, high, material, outline=[[(0, 0), (long, 0), (y1 - RIDGE_Y, high)]], finer=0.8 if room == Rooms.HALL else 0.3)
    else:
        kit.patch((x, y0, z), (0, 1, 0), (0, 0, 1), long, high, material, outline=[[(0, 0), (long, 0), (RIDGE_Y - y0, high)]], finer=0.8 if room == Rooms.HALL else 0.3)


# Outside.


def street(kit, props):
    """An old wall with a low gate, that gives nothing away."""
    R = Rooms
    kit.heap.room = R.STREET
    high = 3.3
    p.wall(kit, (-14, 0.8), (14, 0.8), 0, high, "mossy_plaster", "mossy_stone", [arch(12.8, 15.2, 2.05, 2.85)], 0.4, (R.STREET, R.GARDEN), "stone", colour=PLASTER, finer=(1, 0.8))
    kit.heap.room = R.STREET
    for x0, x1 in ((-14, -1.75), (1.75, 14)):
        kit.box((x0, 0.54, high), (x1, 1.06, high + 0.12), "stone", bevel=0.03, fine=1.0, skip="d")
    # The gatehouse with a small roof.
    for s in (-1, 1):
        kit.box((s * 1.25, 0.42, 0), (s * 1.75, 1.18, high + 0.5), "brick", bevel=0.02, fine=0.7, skip="du")
        kit.box((s * 1.2, 0.36, 0), (s * 1.8, 1.24, 0.35), "stone", bevel=0.03, fine=0.7, skip="d")
        kit.solid((s * 1.25, 0.42, 0), (s * 1.75, 1.18, high + 0.5), BRICK, look="brick")
    kit.box((-1.25, 0.46, 2.95), (1.25, 1.14, high + 0.5), "timber", fine=0.7, skip="we")
    for way in (-1, 1):
        y = 0.8 + way * 0.95
        a, b = (-2.25, y, high + 0.45), (2.25, y, high + 0.45)
        c, d = (1.7, 0.8, high + 1.35), (-1.7, 0.8, high + 1.35)
        q = [a, b, c, d] if way < 0 else [b, a, d, c]
        slope(kit, *q, "shingles", R.STREET if way < 0 else R.GARDEN, (0.18, 0.15, 0.12), 0.05)
        kit.heap.room = R.STREET
        kit.box((-2.2, min(y, 0.8), high + 0.40), (2.2, max(y, 0.8), high + 0.45), "beam", skip="u", fine=0.8)
    for s in (-1, 1):
        kit.fan([(s * 2.25, -0.15, high + 0.45), (s * 2.25, 1.75, high + 0.45), (s * 1.7, 0.8, high + 1.35)], (s, 0, 0.6), "shingles")
    # Old double doors, wide open inwards.
    for s, name in ((-1, "castle_door_left"), (1, "castle_door_right")):
        door = props(name)
        wide = door.size[0]
        leaf = kit.placed((s * 1.16, 1.02, 0.02), 78 if s < 0 else -78)
        leaf.placed((-s * wide / 2, 0, 0), scale=0.98).model(door, tint=(0.75, 0.72, 0.68))
        leaf.solid((min(0, -s * wide), -0.07, 0), (max(0, -s * wide), 0.07, 2.7), (0.14, 0.10, 0.07), look="wood")
        lamp = kit.placed((s * 1.5, 0.40, 2.35))
        p.shining(lamp.placed((0, 0, 0), scale=1.25), props("wall_lamp"), WARM, 6)
        kit.lamp((s * 1.5, 0.12, 2.3), WARM, 26, 0.08)
        p.urn(kit.placed((s * 2.35, 0.25, 0)), props, "bush", 1.0)
    kit.placed((0, 0.45, 3.4)).quad([(-1.1, 0, -0.27), (1.1, 0, -0.27), (1.1, 0, 0.27), (-1.1, 0, 0.27)], "signs", pictures=_uv(p.sign_uv("name")), fine=0.6)
    kit.quad([(-1.2, 0.35, 0.01), (1.2, 0.35, 0.01), (1.2, 1.3, 0.01), (-1.2, 1.3, 0.01)], "cobble", fine=0.6)
    dice = random.Random(3)
    for s in (-1, 1):
        p.ivy(kit, [(s * dice.uniform(2.6, 13.6), 0.8 + dice.uniform(-0.12, 0.12), high + 0.08) for _ in range(9)], dice, props, (0.5, 0.85), ("fern", "bush", "fern"))
    for x, which in ((-7.6, 1), (8.4, 3)):
        p.mural(kit.placed((x, 0.6, 1.75)), which, 2.3, 2.3, tint=(0.9, 0.9, 0.9))
    front = kit.placed((0, 0.6, 0))
    for a, b, deep in ((-13.8, -9.2, 1.5), (-5.6, -2.2, 0.8), (2.3, 6.4, 0.9), (10.3, 13.8, 1.7)):
        p.overgrown(front, a, b, high + 0.12, deep, dice, 0.9)
    # Somebody who looks at everybody who wants to go in.
    kit.person((-1.95, 0.12, 0.012), "guard", 180)


def _uv(it):
    u, v, du, dv = it
    return [(u, v), (u + du, v), (u + du, v + dv), (u, v + dv)]


def garden(kit, props):
    R = Rooms
    kit.heap.room = R.GARDEN
    dice = random.Random(11)
    # The ground, and the walls at both sides. The island lies lower below them, by up to
    # as much as a house may stand on a slope.
    p.floor(kit, -13.75, 1.0, 13.75, FRONT, 0.012, "cobble", finer=0.8)
    kit.solid((-14, 0.35, -1.8), (14, FRONT + 0.1, 0.012), None)
    kit.solid((-12.6, 10.25, -0.2), (12.6, FRONT + 0.1, 0.03), None)
    for s in (-1, 1):
        a, b = ((-13.85, FRONT), (-13.85, 1.0)) if s < 0 else ((13.85, 1.0), (13.85, FRONT))
        p.wall(kit, a, b, 0, 3.6, "mossy_plaster", "mossy_stone", (), 0.3, (R.SHELL, R.GARDEN), colour=PLASTER, finer=(0.3, 0.8))
        kit.heap.room = R.GARDEN
        kit.box((min(s * 13.65, s * 14.0), 1.0, 3.6), (max(s * 13.65, s * 14.0), FRONT, 3.7), "stone", bevel=0.02, fine=1.2, skip="d")
    # Slabs that lead to the bridge, and from there to the doors.
    for k in range(9):
        y = 1.7 + k * 0.58
        x = 0.25 * math.sin(k * 0.7) + dice.uniform(-0.05, 0.05)
        kit.placed((x, y, 0), dice.uniform(-6, 6)).box((-0.85, -0.25, 0), (0.85, 0.25, 0.05), "stone", bevel=0.018, skip="d")
    p.floor(kit, -12.6, 10.3, 12.6, FRONT, 0.03, "terracotta", finer=1.0, tint=(0.8, 0.7, 0.62))
    kit.box((-12.6, 10.18, 0.0), (12.6, 10.32, 0.06), "stone", bevel=0.02, fine=1.0, skip="d")
    # Two steps along the front of the house.
    for y, z in ((14.3, 0.15), (14.65, 0.30)):
        kit.box((-6.2, y, z - 0.15), (9.6, FRONT + 0.02, z), "stone", bevel=0.02, fine=0.9, skip="d")
    kit.solid((-6.2, 14.65, 0), (9.6, FRONT + 0.05, 0.30), (0.3, 0.28, 0.24))
    kit.solid((-6.2, 14.3, 0), (9.6, 14.7, 0.15), (0.3, 0.28, 0.24))

    pond(kit, props, dice)
    waterfall(kit, props)
    garden_bar(kit, props)
    ruin(kit, props, dice)
    kit.heap.room = R.GARDEN
    green(kit)
    # Two who talk by the water, one who looks at it from the bridge, and two on their way.
    for x, y, a in ((-3.1, 11.3, -60), (-2.3, 11.7, 120), (3.3, 10.6, 25), (3.8, 11.5, 195)):
        kit.person((x, y, 0.03), "talk", a)
    kit.person((-0.72, 7.3, 0.02 + 0.74 * math.sin(math.pi * (7.3 - 5.55) / 4.6) ** 0.8), "talk", 90)

    # The front of the house: doors, shutters, lamps.
    kit.heap.room = R.GARDEN
    front = FRONT
    for x, wide, angle in ((-3.8, 1.1, 82), (3.55, 0.85, 80), (7.55, 0.85, 4)):
        for s in (-1, 1):
            p.french_door(kit.placed((x + s * wide, front + 0.10, IN)), wide, 2.62, angle, hand=-s, material="green_planks")
    for x in (-11.05, -7.65, 11.45):
        p.shutters(kit.placed((x, front, IN + 0.9)), 1.7 if x < 0 else 1.5, 1.8, 0)
        kit.box((x - 0.95, front - 0.10, IN + 0.80), (x + 0.95, front + 0.02, IN + 0.90), "stone", bevel=0.01, skip="n")
    for x in (-5.5, -2.1, 2.1, 5.55, 9.2):
        p.shining(kit.placed((x, front, 2.55), scale=1.2), props("sconce"), WARM, 8)
        kit.lamp((x, front - 0.25, 2.55), WARM, 26, 0.06)
    p.sign(kit.placed((-3.8, front - 0.02, 3.55)), "bar", 1.1, 0.55)
    kit.lamp((-3.8, front - 0.5, 4.2), WARM, 16, 0.05, aim=(0, 0.6, -1), cone=90)
    # Tables between the bridge and the doors.
    for x, y, a in ((-9.6, 12.4, 10), (-6.3, 12.0, 60), (9.4, 12.6, -30), (5.7, 11.8, 100), (2.3, 12.5, 20)):
        table(kit, props, x, y, 0.03, a, "garden_table", "garden_chair", (0, 180) if x != 2.3 else (0, 120, 240), 0.62)
        p.shining(kit.placed((x, y, 0.03 + 0.735), scale=0.9), props("brass_lantern"), CANDLE, 5)
        kit.lamp((x, y, 0.95), CANDLE, 5, 0.04)
    # Bulbs above everything.
    for a, b in (((-13.6, 11.0, 3.6), (-0.5, FRONT, 4.6)), ((-0.5, FRONT, 4.6), (13.6, 10.6, 3.6)), ((-13.6, 14.0, 3.5), (0, 9.8, 4.0)), ((0, 9.8, 4.0), (13.6, 14.2, 3.5)), ((-1.7, 1.2, 3.8), (0, 9.8, 4.0))):
        p.string(kit, a, b, 0.5, 0.62)
    lamp_post(kit, props, -1.7, 9.9)
    lamp_post(kit, props, 1.9, 5.9)
    # A jungle along the walls.
    spots = []
    for k in range(26):
        s = -1 if k % 2 else 1
        spots.append((s * dice.uniform(12.2, 13.4), dice.uniform(1.6, 14.4)))
    for k in range(16):
        spots.append((dice.uniform(-12.5, -2.6), dice.uniform(1.4, 2.4)) if k % 2 else (dice.uniform(2.6, 5.6), dice.uniform(1.4, 2.4)))
    for x, y in spots:
        if -13.4 < x < -10.5 and 5.4 < y < 10:
            continue
        if x > 5.9 and y < 9.6:
            continue
        name = ("pachira", "fern", "calathea", "anthurium", "ficus", "fern", "bush")[dice.randrange(7)]
        size = {"pachira": 1.5, "fern": 1.3, "calathea": 1.5, "anthurium": 1.6, "ficus": 1.7, "bush": 1.3}[name] * dice.uniform(0.8, 1.25)
        kit.placed((x, y, 0), dice.uniform(0, 360), scale=size).model(props(name))
    for x, y, colour in ((-12.8, 3.4, GREEN), (-7.0, 1.6, AMBER), (12.9, 11.6, GREEN), (4.2, 1.7, RED), (-12.9, 12.9, AMBER)):
        kit.lamp((x, y, 0.35), colour, 34, 0.05, aim=(0.02, 0.05, 1), cone=140)
    # Palms, which the game grows itself.
    for x, y, size in ((-11.6, 3.0, 1.0), (-5.0, 3.0, 0.9), (4.6, 3.6, 0.85), (-12.6, 11.4, 1.05), (12.7, 13.2, 1.0), (10.9, 6.6, 1.1)):
        kit.heap.palms.append((x, y, 0.0, size))


def green(kit):
    """What climbs over the walls of the garden and the front of the house."""
    dice = random.Random(12)
    west, east = kit.placed((-13.7, 1.0, 0), 90), kit.placed((13.7, FRONT, 0), -90)
    for own, spans in ((west, ((0.2, 5.2, 2.6), (8.3, 13.9, 2.7))), (east, ((0.2, 6.2, 2.8),)), (kit.placed((14, 1.0, 0), 180), ((0.4, 7.2, 1.2), (8.0, 12.0, 1.7), (16.0, 27.6, 2.3)))):
        for a, b, deep in spans:
            p.overgrown(own, a, b, 3.72, deep, dice, 1.0, 0.72)
    front = kit.placed((LEFT, FRONT, 0))
    for a, b, top, deep in ((0.0, 4.2, UP + 0.5, 2.0), (4.2, 8.4, UP + 0.5, 0.9), (11.2, 13.1, UP + 0.5, 1.5), (13.4, 14.6, 7.6, 3.6), (25.4, 26.9, 8.3, 5.2)):
        p.overgrown(front, a, b, top, deep, dice, 1.25, 0.66)
    for x, high, wide in ((17.9, 6.1, 1.1), (22.9, 7.3, 1.3)):
        p.climber(front, x, high, dice, wide)


def lamp_post(kit, props, x, y, z=0.0, power=60, scale=0.95):
    own = kit.placed((x, y, z), scale=scale)
    p.shining(own, props("street_lamp"), WARM, 6)
    kit.lamp((x, y, z + 3.45 * scale), WARM, power, 0.12)
    kit.solid((x - 0.12, y - 0.12, z), (x + 0.12, y + 0.12, z + 3.4), None, look="iron", soft=True)


def table(kit, props, x, y, z, degrees, table_name, chair, turns, away, solid=0.36, chairs_soft=True):
    """A table with chairs that face it."""
    own = kit.placed((x, y, z), degrees)
    own.model(props(table_name))
    r = solid
    own.solid((-r, -r, 0), (r, r, props(table_name).size[2]), None, soft=True)
    for a in turns:
        seat = own.placed((away * math.sin(math.radians(a)), -away * math.cos(math.radians(a)), 0), a + 180)
        seat.model(props(chair))
        seat.solid((-0.22, -0.22, 0), (0.22, 0.24, 0.5), None, soft=True)
        guests(seat, props(chair), "dine")


def guests(kit, prop, what="sit"):
    """Whoever sits on a chair or a sofa, looking the way that it does."""
    seats = sits(prop)
    for at, arms, back in seats:
        kit.person(at, what, 180, 0.5 if len(seats) > 1 else 0.0, arms, back)


def pond(kit, props, dice):
    """A stream between kerbs, with a bridge."""
    R = Rooms
    y0, y1 = 6.5, 9.2
    x0, x1 = -13.6, 5.2
    kerb = 0.42
    for a, b, c, d in ((x0, y0 - 0.35, x1 + 0.35, y0), (x0, y1, x1 + 0.35, y1 + 0.35), (x1, y0, x1 + 0.35, y1)):
        kit.box((a, b, 0), (c, d, kerb), "mossy_stone", bevel=0.03, fine=0.8, skip="d")
        kit.solid((a, b, 0), (c, d, kerb), (0.2, 0.2, 0.16))
    kit.solid((x0, y0, 0), (x1, y1, 0.10), None)
    kit.patch((x0, y0, 0.05), (1, 0, 0), (0, 1, 0), x1 - x0, y1 - y0, "mosaic", tint=(0.10, 0.20, 0.17))
    kit.quad([(x0, y0, 0.34), (x1, y0, 0.34), (x1, y1, 0.34), (x0, y1, 0.34)], "water", fine=0.6)
    for k in range(26):
        x = dice.choice((dice.uniform(-12.6, -2.0), dice.uniform(2.0, 5.0)))
        kit.placed((x, dice.uniform(y0 + 0.25, y1 - 0.25), 0.345), dice.uniform(0, 360)).disc((0, 0, 0), dice.uniform(0.09, 0.20), "leafy", tint=(1.2, 1.5, 1.0), sides=9)
    for k in range(22):
        x = dice.choice((dice.uniform(-12.8, -1.7), dice.uniform(1.8, 5.2)))
        y = dice.choice((y0 - 0.17, y1 + 0.17))
        kit.placed((x, y, kerb), dice.uniform(0, 360), scale=dice.uniform(0.6, 1.1)).model(props(("fern", "calathea", "anthurium")[k % 3]))
    for x, colour in ((-9.0, GREEN), (-4.0, AMBER), (3.4, GREEN)):
        kit.lamp((x, 7.8, 0.22), colour, 20, 0.05, aim=(0, 0.02, 1), cone=160)
    # The bridge: an arch of planks, 2.2 m wide.
    n = 12
    a, b = y0 - 0.95, y1 + 0.95
    points = [(a + (b - a) * k / n, 0.02 + 0.74 * math.sin(math.pi * k / n) ** 0.8) for k in range(n + 1)]
    for (ya, za), (yb, zb) in zip(points, points[1:]):
        own = kit.placed((0, ya, za), 0, math.degrees(math.atan2(zb - za, yb - ya)))
        long = math.hypot(yb - ya, zb - za)
        for j in range(2):
            own.box((-1.1, j * long / 2 + 0.008, -0.05), (1.1, (j + 1) * long / 2 - 0.008, 0), "deck", bevel=0.006, fine=0.8, spin=True)
        p.ramp(kit, -1.1, 1.1, ya, yb, za, zb, (0.3, 0.24, 0.18))
        for s in (-1, 1):
            kit.beam((s * 1.08, ya, za - 0.14), (s * 1.08, yb, zb - 0.14), 0.09, 0.22, "beam")
            kit.beam((s * 1.08, ya, za + 0.92), (s * 1.08, yb, zb + 0.92), 0.07, 0.06, "lacquer")
            kit.beam((s * 1.08, ya, za + 0.48), (s * 1.08, yb, zb + 0.48), 0.04, 0.04, "lacquer")
            kit.solid((s * 1.08 - 0.05, ya, min(za, zb)), (s * 1.08 + 0.05, yb, max(za, zb) + 0.94), None, soft=True)
    for k in range(0, n + 1, 2):
        for s in (-1, 1):
            y, z = points[k]
            kit.box((s * 1.08 - 0.045, y - 0.045, z - 0.2), (s * 1.08 + 0.045, y + 0.045, z + 1.02), "lacquer", bevel=0.01, skip="d")
            if k in (0, n):
                p.shining(kit.placed((s * 1.08, y, z + 1.02), scale=0.62), props("wood_lantern"), CANDLE, 5)
                kit.lamp((s * 1.08, y, z + 1.45), CANDLE, 9, 0.05)


def waterfall(kit, props):
    """Water runs down old steps of stone at the left wall."""
    kit.heap.room = Rooms.GARDEN
    x = -13.68
    for k, (deep, low, high, y0, y1) in enumerate(((0.5, 0.0, 2.9, 6.6, 9.1), (0.95, 0.0, 1.9, 6.9, 8.9), (1.45, 0.0, 0.95, 6.75, 9.0))):
        kit.box((x, y0, low), (x + deep, y1, high), "mossy_stone", bevel=0.05, fine=0.6, skip="dw", shift=vec(0.3 * k, 0.7 * k, 0.2 * k))
        kit.solid((x, y0, low), (x + deep, y1, high), (0.2, 0.2, 0.16))
    for (x0, z0), (x1, z1), y0, y1 in ((((-13.18), 2.9), (-12.71, 1.9), 7.3, 8.5), ((-12.70, 1.9), (-12.2, 0.95), 7.2, 8.6), ((-12.2, 0.95), (-11.95, 0.34), 7.1, 8.7)):
        def sheet(s, t, x0=x0, z0=z0, x1=x1, z1=z1, y0=y0, y1=y1):
            down = 1 - t
            return x0 + 0.05 + (x1 - x0) * down * 0.35 + 0.06 * np.sin(s * 9), y1 + (y0 - y1) * s, z0 + 0.02 - (z0 - z1) * down**1.5
        kit.surface(sheet, 10, 6, "falling", metres=(1.2, 1.0))
    head = kit.placed((x + 0.34, 7.85, 3.02), 90, scale=2.0)
    head.model(props("lion_head"), tint=(0.62, 0.66, 0.58))
    dice = random.Random(8)
    for k in range(12):
        kit.placed((x + dice.uniform(0.15, 1.3), dice.choice((6.7, 9.0)) + dice.uniform(-0.2, 0.2), dice.uniform(0.9, 2.4)), dice.uniform(0, 360), scale=dice.uniform(0.6, 1.0)).model(props("fern"))
    kit.lamp((-12.0, 7.8, 0.5), (0.35, 0.85, 1.0), 40, 0.1, aim=(-0.6, 0, 1), cone=150)


def ruin(kit, props, dice):
    """What is left of an older house: an arch and a seat below it."""
    kit.heap.room = Rooms.GARDEN
    own = kit.placed((-9.3, 4.7, 0), 0)
    p.wall(own, (-2.2, 0), (2.2, 0), 0, 3.0, "brick_plaster", "brick_plaster", [arch(1.15, 3.25, 1.75, 2.6)], 0.42, (Rooms.GARDEN, Rooms.GARDEN), "brick", colour=BRICK, top="mossy_stone")
    kit.heap.room = Rooms.GARDEN
    for x0, x1, z in ((-2.2, -1.3, 0.45), (-1.3, -0.5, 0.2), (1.4, 2.2, 0.3)):
        own.box((x0, -0.21, 3.0), (x1, 0.21, 3.0 + z), "brick", bevel=0.03, fine=0.6, skip="d")
    seat = kit.placed((-9.3, 3.5, 0), 180)
    seat.model(props("bench"), tint=(0.8, 0.85, 0.8))
    seat.solid((-0.6, -0.25, 0), (0.6, 0.25, 0.5), None, soft=True)
    guests(seat, props("bench"))
    kit.placed((-11.0, 3.6, 0), 30).model(props("barrel"))
    kit.solid((-11.35, 3.25, 0), (-10.65, 3.95, 0.87), None, soft=True)
    p.shining(kit.placed((-11.0, 3.6, 0.88)), props("candles"), CANDLE, 6)
    kit.lamp((-11.0, 3.6, 1.4), CANDLE, 14, 0.05)
    p.ivy(own, [(-1.8, 0, 3.4), (1.7, 0, 3.25), (0.2, 0, 2.95), (-0.7, 0.1, 3.1)], dice, props, (0.6, 0.9))
    cat = kit.placed((-7.6, 4.7, 0), 200, scale=1.6)
    cat.model(props("cat_statue"))


def garden_bar(kit, props):
    """A small bar of timber below palms, lit in red."""
    R = Rooms
    kit.heap.room = R.GARDEN
    dice = random.Random(21)
    x0, x1, y0, y1 = 6.6, 13.3, 2.2, 8.4
    p.floor(kit, x0 - 0.3, y0 - 0.3, x1 + 0.3, y1 + 0.5, 0.06, "deck", finer=1.2)
    kit.box((x0 - 0.3, y0 - 0.3, 0), (x1 + 0.3, y1 + 0.5, 0.058), "beam", skip="du", fine=1.0)
    kit.solid((x0 - 0.3, y0 - 0.3, -0.2), (x1 + 0.3, y1 + 0.5, 0.06), None)
    for x in (x0, 10.0, x1 - 0.1):
        for y in (y0, y1):
            p.post(kit, x, y, 0.06, 2.75, 0.17, "timber", colour=DARK)
    for y in (y0, 4.3, 6.3, y1):
        kit.beam((x0 - 0.5, y, 2.82), (x1 + 0.35, y, 3.12), 0.12, 0.18, "beam")
    # A roof of old iron that falls to the path.
    slope(kit, (x0 - 0.6, y1 + 0.5, 2.92), (x0 - 0.6, y0 - 0.5, 2.92), (x1 + 0.4, y0 - 0.5, 3.24), (x1 + 0.4, y1 + 0.5, 3.24), "rust", R.GARDEN, (0.25, 0.16, 0.11), 0.05)
    slope(kit, (x1 + 0.4, y1 + 0.5, 3.20), (x1 + 0.4, y0 - 0.5, 3.20), (x0 - 0.6, y0 - 0.5, 2.88), (x0 - 0.6, y1 + 0.5, 2.88), "red_iron", R.GARDEN)
    # The counter around the barman.
    p.counter(kit.placed((9.2, 7.6, 0.06), -90), 4.6, 0.62, 1.10, "timber", lit=RED, power=30, ends="we")
    back = kit.placed((13.55, 5.4, 0.06), -90)
    for k in range(4):
        p.shelf_box(back, -2.3 + k * 1.15, 1.0, -1.17 + k * 1.15, 1.55, dice, light=RED if k % 2 else AMBER, power=5)
        p.shelf_box(back, -2.3 + k * 1.15, 1.55, -1.17 + k * 1.15, 2.1, dice, light=AMBER if k % 2 else RED, power=5)
    back.box((-2.4, -0.5, 0), (2.4, 0, 0.98), "timber", fine=0.7, skip="dn", bevel=0.01)
    back.solid((-2.4, -0.5, 0), (2.4, 0, 2.1), None)
    kit.person((10.45, 5.4, 0.06), "serve", 90, 1.5)
    for x, y, a in ((8.45, 7.4, -80), (7.75, 7.0, -130), (7.6, 4.4, -100), (7.3, 3.4, -40)):
        kit.person((x, y, 0.06), "talk", a)
    for k, y in enumerate((3.6, 4.6, 5.6, 6.6)):
        kit.placed((8.55, y, 0.06), dice.uniform(0, 360)).model(props("metal_stool"), tint=(0.8, 0.5, 0.4))
        kit.person((8.52, y, 0.06 + props("metal_stool").size[2]), "stool", -90)
        kit.solid((8.38, y - 0.17, 0.06), (8.72, y + 0.17, 0.85), None, soft=True)
    strokes, wide = p.letters("SELVA", 0.5)
    sign = kit.placed((x0 - 0.42, 5.3 + wide / 2, 2.34), -90)
    p.neon(sign, strokes, RED, 0.013, 9)
    kit.box((x0 - 0.38, 5.3 - wide / 2 - 0.15, 2.22), (x0 - 0.33, 5.3 + wide / 2 + 0.15, 2.92), "black_planks", fine=0.6)
    kit.lamp((x0 - 0.7, 5.3, 2.55), RED, 60, 0.1, size=(wide, 0.4), aim=(-1, 0, -0.35))
    for y in (3.3, 5.3, 7.3):
        p.hang(kit, props("ship_lamp"), (10.2, y, 2.98), 0.05, 0.6, power=0)
        p.bulb(kit, (10.2, y, 2.98 - 0.05 - 0.66), RED, 0.05, 8, socket=False)
        kit.lamp((10.2, y, 2.98 - 0.75), RED, 60, 0.07, aim=(0, 0, -1), cone=150)
    p.string(kit, (x0 - 0.5, y0 - 0.4, 2.86), (x0 - 0.5, y1 + 0.4, 2.86), 0.12, 0.42, AMBER)


# Inside.


def bar_hall(kit, props):
    """Bricks, dark beams, and a bar as long as the room."""
    R = Rooms
    kit.heap.room = R.BAR
    dice = random.Random(31)
    x0, x1, y0, y1 = LEFT + 0.3, MID - 0.2, FRONT + 0.3, DEEP - 0.2
    # Heavy beams across, on a beam in the middle with posts.
    for k in range(6):
        y = y0 + 0.5 + k * 1.93
        kit.box((x0, y - 0.11, UNDER - 0.26), (x1, y + 0.11, UNDER), "beam", bevel=0.015, fine=0.8, skip="weu", spin=True)
    kit.box((-6.86, y0, UNDER - 0.56), (-6.60, y1, UNDER - 0.26), "beam", bevel=0.015, fine=0.8, skip="sn", spin=True)
    for y in (18.4, 22.6):
        p.post(kit, -6.73, y, IN, UNDER - 0.56, 0.24)
        p.books_around(kit, -6.73, y, IN + 2.62, dice)
    for x, y, a in ((-6.0, 19.6, 30), (-5.55, 20.35, 205), (-7.3, 25.2, -10), (-1.6, 18.9, 70), (-2.4, 19.1, -100)):
        kit.person((x, y, IN), "talk", a)
    # The wall behind the bar: boxes of bottles, each lit on its own.
    long = 9.4
    back = kit.placed((x0, 16.0, IN), 90)
    back.box((-0.1, -0.62, 0), (long + 0.1, 0, 0.92), "panel", fine=0.6, skip="dn", bevel=0.01)
    back.box((-0.15, -0.68, 0.92), (long + 0.15, 0, 0.97), "counter", bevel=0.012, fine=0.6)
    back.solid((-0.1, -0.62, 0), (long + 0.1, 0, 3.4), None)
    n = 8
    w = long / n
    for k in range(n):
        if k == 4:
            continue
        for row in range(3):
            z = 1.18 + row * 0.62
            p.shelf_box(back, k * w + 0.03, z, (k + 1) * w - 0.03, z + 0.60, dice, light=WARM if (k + row) % 5 else GREEN, power=6.0)
    # In its middle a mirror, a clock and a horse.
    c = 4.5 * w
    back.box((c - w / 2 + 0.03, -0.10, 1.18), (c + w / 2 - 0.03, 0, 3.02), "carved", fine=0.5, skip="n", bevel=0.01, shift=vec(-(c - w / 2) - 0.0, 0, -1.2))
    back.placed((c, -0.11, 1.85), scale=1.15).model(props("mirror"))
    glassy(back.placed((c, -0.125, 1.80)), 0.36, 0.62)
    back.placed((c, -0.26, 2.42), 0, scale=0.8).model(props("horse_head"), tint=(0.5, 0.36, 0.22))
    back.box((-0.1, -0.34, 3.06), (long + 0.1, 0, 3.14), "beam", bevel=0.01, fine=0.7, spin=False)
    back.box((-0.1, -0.30, 3.14), (long + 0.1, 0, UNDER - IN), "books", fine=0.6, skip="dnu", shift=vec(0, 0, -3.14))
    # Glasses hang above the counter in blue light.
    front = x0 + 2.10
    bar = kit.placed((front, 16.0, IN), 90)
    for y, reach in ((18.0, 1.4), (22.6, 1.8)):
        kit.person((x0 + 1.03, y, IN), "serve", -90, reach)
    p.counter(bar, long, 0.66, 1.12, "carved", lit=AMBER, power=34)
    for s in (-0.02, 0.62):
        bar.box((0.2, s - 0.03, 2.36), (long - 0.2, s + 0.03, 2.42), "beam", fine=0.8, spin=True)
    for k in range(6):
        x = 0.3 + k * (long - 0.6) / 5
        bar.rod((x, 0.3, 2.42), (x, 0.3, UNDER - IN), 0.012, "black_iron", sides=5)
        bar.box((x - 0.02, -0.02, 2.38), (x + 0.02, 0.62, 2.41), "black_iron")
    for row in range(4):
        for k in range(int((long - 0.6) / 0.115)):
            if dice.random() < 0.86:
                own = bar.placed((0.3 + k * 0.115, 0.06 + row * 0.155, 2.36), 0, 180)
                p.glass(own, dice, (row + k // 7) % 3)
    for k in range(5):
        x = 0.9 + k * 1.9
        bar.lamp((x, 0.3, 2.62), BLUE, 24, 0.05, size=(1.6, 0.1), aim=(0, 0, -1))
        bar.quad([(x - 0.8, 0.27, 2.47), (x + 0.8, 0.27, 2.47), (x + 0.8, 0.33, 2.47), (x - 0.8, 0.33, 2.47)][::-1], "glow", tint=np.array(BLUE) * 3)
    # What stands on the counter.
    bar.placed((7.9, 0.32, 1.12), 180, scale=0.72).model(props("cash_register"))
    for x, y in ((0.7, 0.34), (2.4, 0.4), (3.0, 0.36), (5.4, 0.36), (6.3, 0.42), (8.9, 0.36)):
        p.shining(bar.placed((x, y, 1.12), scale=1.0), props("brass_lantern" if x < 3 else "candles"), CANDLE, 5)
        bar.lamp((x, y, 1.36), CANDLE, 5, 0.03)
    for k in range(16):
        own = bar.placed((dice.uniform(0.3, long - 0.4), dice.uniform(-0.02, 0.45), 1.12), dice.uniform(0, 360))
        if k % 3:
            p.glass(own, dice)
        else:
            p.bottle(own, dice)
    for k in range(9):
        y = 16.65 + k * 1.02
        kit.placed((front + 0.60, y, IN), dice.uniform(0, 360)).model(props("bar_stool"))
        kit.solid((front + 0.40, y - 0.2, IN), (front + 0.80, y + 0.2, IN + 0.78), None, soft=True)
        kit.person((front + 0.63, y, IN + props("bar_stool").size[2]), "stool", 90)
    for y, a in ((17.15, 100), (21.3, 75), (24.3, 95)):
        kit.person((front + 0.42, y, IN), "lean", a)
    for k in range(5):
        p.hang(kit, props("ship_lamp"), (front + 0.35, 16.9 + k * 1.9, UNDER - 0.26), 0.12, 0.62, power=0, tint=(0.4, 0.75, 0.6) if k % 2 else (0.8, 0.35, 0.3))
        p.bulb(kit, (front + 0.35, 16.9 + k * 1.9, UNDER - 0.26 - 0.12 - 0.68), WARM, 0.045, 8, socket=False)
        kit.lamp((front + 0.35, 16.9 + k * 1.9, UNDER - 1.10), WARM, 46, 0.05, aim=(0, 0, -1), cone=140)
    # Pans and pots on chains above the end of the bar.
    for k in range(9):
        own = kit.placed((x0 + 1.0 + 0.3 * math.sin(k * 2.1), 16.4 + k * 1.05, UNDER - 0.30), dice.uniform(0, 360))
        long_ = dice.uniform(0.15, 0.4)
        own.rod((0, 0, 0), (0, 0, -long_), 0.004, "black_iron", sides=3)
        name = ("pan", "pot", "pan", "low_pot")[k % 4]
        if name == "pan":
            own.placed((0, 0, -long_), 0, 90, scale=0.9).model(props(name))
        else:
            own.placed((0, 0, -long_ - props(name).size[2]), scale=0.9).model(props(name))
    # Tables in the room, below chandeliers.
    for x, y, a, turns in ((-8.35, 20.5, 20, (0, 90, 180, 270)), (-5.1, 17.4, 45, (0, 120, 240)), (-3.0, 20.9, 10, (0, 90, 180, 270)), (-5.0, 23.9, 70, (0, 120, 240)), (-2.4, 24.7, 0, (90, 270))):
        table(kit, props, x, y, IN, a, "round_table", "dining_chair" if int(x) % 2 else "wood_chair", turns, 0.86, 0.45)
        p.shining(kit.placed((x + 0.05, y, IN + 0.79)), props("candles"), CANDLE, 5)
        kit.lamp((x, y, IN + 1.28), CANDLE, 9, 0.04)
        for k in range(3):
            p.glass(kit.placed((x + dice.uniform(-0.3, 0.3), y + dice.uniform(-0.3, 0.3), IN + 0.785)), dice)
    p.hang(kit, props("chandelier"), (-4.1, 20.4, UNDER - 0.02), 0.25, 1.25, 20, power=110, glow=5)
    p.hang(kit, props("candle_chandelier"), (-8.7, 23.6, UNDER - 0.26), 0.10, 1.0, 0, power=80, glow=1.4)
    p.hang(kit, props("candle_chandelier"), (-8.7, 17.6, UNDER - 0.26), 0.10, 1.0, 40, power=80, glow=1.4)
    # The wall to the garden and the one to the lounge.
    east = kit.placed((MID - 0.2, 26.0, IN), -90)
    for at, which, z in ((0.75, 0, 1.75), (5.1, 4, 1.9), (9.6, 7, 1.75)):
        own = east.placed((at, 0, z))
        p.picture(own, None, (0.72, 1.08), p.poster_uv(which))
        poster_frame(own, 0.72, 1.08)
        p.shining(own.placed((0, 0, 0.75), scale=1.0), props("sconce"), WARM, 7)
        own.lamp((0, -0.24, 0.80), WARM, 14, 0.05)
    p.skirt(kit, (MID - 0.2, 26.0), (MID - 0.2, FRONT + 0.3), IN, IN + 1.05, "tin", [(1.5, 3.7), (6.3, 8.5)])
    south = kit.placed((MID - 0.2, FRONT + 0.3, IN), 180)
    south.placed((5.35, -0.28, 0)).model(props("grandfather_clock"), tint=(0.8, 0.7, 0.62))
    south.solid((5.0, -0.5, 0), (5.7, 0, 2.2), None, soft=True)
    p.skirt(kit, (MID - 0.2, FRONT + 0.3), (x0, FRONT + 0.3), IN, IN + 0.88, "tin", [(2.15, 4.45)])
    # Towards the dance hall.
    north = kit.placed((x0, DEEP - 0.2, IN))
    north.placed((8.9, -0.30, 0)).model(props("gothic_cabinet"), tint=(0.8, 0.7, 0.62))
    north.solid((8.0, -0.85, 0), (9.8, 0, 2.36), None, soft=True)
    north.placed((10.95, -0.32, 0)).model(props("barrel"))
    north.solid((10.6, -0.7, 0), (11.3, 0, 0.87), None, soft=True)
    p.urn(north.placed((11.9, -0.42, 0)), props, "ficus", 1.15)
    north.placed((2.2, -0.30, 1.55), scale=1.15).model(props("bull_head"), tint=(0.7, 0.6, 0.5))
    north.box((1.95, -0.40, 1.50), (2.45, 0, 1.55), "beam", bevel=0.008)
    arch_bulbs(north, 3.7, 6.9, 2.3, 3.3, AMBER)
    p.rug(kit, -4.1, 20.6, IN, 2.6, 4.6, 0, 4)


def poster_frame(own, wide, high, material="beam", deep=0.035, edge=0.05):
    w, h = wide / 2, high / 2
    for x0, z0, x1, z1 in ((-w - edge, -h - edge, w + edge, -h), (-w - edge, h, w + edge, h + edge), (-w - edge, -h, -w, h), (w, -h, w + edge, h)):
        own.box((x0, -deep, z0), (x1, 0, z1), material, bevel=0.006, skip="n", spin=z1 - z0 > x1 - x0)


def glassy(own, wide, high):
    """The glass of a mirror. It looks to -y, and the game shows people in it."""
    own.quad([(-wide / 2, 0, -high / 2), (wide / 2, 0, -high / 2), (wide / 2, 0, high / 2), (-wide / 2, 0, high / 2)], "mirror")
    own.heap.mirrors.append(dict(room=own.heap.room, at=own.world((0, 0, 0)).round(3).tolist(), faces=own.turned((0, -1, 0)).round(6).tolist(),
                                 wide=wide * own.scale, high=high * own.scale))


def arch_bulbs(own, left, right, spring, top, colour, power=4, gap=0.32):
    """Bulbs around an arch, as at a fair."""
    middle, half = 0.5 * (left + right), 0.5 * (right - left) + 0.14
    points = [(middle - half, z) for z in np.arange(0.3, spring, gap)]
    n = int(math.pi * 0.5 * (half + top - spring) / gap)
    points += [(middle - half * math.cos(math.pi * k / n), spring + (top - spring + 0.14) * math.sin(math.pi * k / n)) for k in range(n + 1)]
    points += [(middle + half, z) for z in np.arange(0.3, spring, gap)][::-1]
    for k, (x, z) in enumerate(points):
        p.bulb(own, (x, -0.04, z), colour, 0.026, 7, socket=False, sides=5)
        if k % 4 == 1:
            own.lamp((x, -0.12, z), colour, power * 3, 0.05)
    own.tube([(x, -0.012, z) for x, z in points], 0.012, "black_iron", sides=4)


def lounge(kit, props):
    """Paper umbrellas from wall to wall, lanterns, leather, and old things from China."""
    R = Rooms
    kit.heap.room = R.LOUNGE
    dice = random.Random(41)
    x0, x1, y0, y1 = MID + 0.2, RIGHT - 0.3, FRONT + 0.3, DEEP - 0.2
    # Iron trusses below the red ceiling.
    for k in range(5):
        y = y0 + 1.05 + k * 2.15
        kit.beam((x0, y, UNDER - 0.08), (x1, y, UNDER - 0.08), 0.07, 0.10, "black_iron")
        kit.beam((x0, y, UNDER - 0.40), (x1, y, UNDER - 0.40), 0.05, 0.05, "black_iron")
        n = 18
        for j in range(n):
            a, b = x0 + (x1 - x0) * j / n, x0 + (x1 - x0) * (j + 1) / n
            m = 0.5 * (a + b)
            kit.rod((a, y, UNDER - 0.40), (m, y, UNDER - 0.10), 0.012, "black_iron", sides=4)
            kit.rod((m, y, UNDER - 0.10), (b, y, UNDER - 0.40), 0.012, "black_iron", sides=4)
    placed = []
    tries = 0
    while len(placed) < 34 and tries < 4000:
        tries += 1
        r = dice.uniform(0.42, 0.78)
        x, y = dice.uniform(x0 + 0.5, x1 - 0.5), dice.uniform(y0 + 0.5, y1 - 0.5)
        if math.hypot(x - 6.9, y - 20.7) < 1.5 or any(math.hypot(x - a, y - b) < 0.82 * (r + c) for a, b, c in placed):
            continue
        placed.append((x, y, r))
        z = UNDER - dice.uniform(0.42, 1.0)
        p.umbrella(kit, (x, y, z), r, dice.choice((0, 0, 1, 1, 2, 3)), dice.uniform(-16, 16), dice.uniform(0, 360), glow=0.05)
    count = 0
    while count < 17:
        x, y = dice.uniform(x0 + 0.6, x1 - 0.6), dice.uniform(y0 + 0.6, y1 - 0.6)
        if math.hypot(x - 6.9, y - 20.7) < 1.4 or min(math.hypot(x - a, y - b) - 0.75 * c for a, b, c in placed) < 0.10:
            if dice.random() > 0.02:
                continue
        size = dice.uniform(0.16, 0.27)
        drop = dice.uniform(0.35, 1.05)
        p.lantern(kit, (x, y, UNDER - 0.35 - drop - size * 0.8), size, ((1.0, 0.055, 0.02), (1.0, 0.17, 0.03), (1.0, 0.035, 0.02))[count % 3], 0.85, 46, drop + 0.25, (1.0, 0.30, 0.10))
        placed.append((x, y, size))
        count += 1
    p.hang(kit, props("glass_chandelier"), (6.9, 20.7, UNDER - 0.05), 0.55, 1.7, 0, power=150, glow=6)
    # Sofas around the dark floor.
    p.rug(kit, 6.9, 20.7, IN, 3.0, 4.4, 1, 90)
    middle = kit.placed((6.9, 20.7, IN))
    middle.placed((0, 0, 0), 0).model(props("coffee_table"))
    middle.solid((-0.6, -0.6, 0), (0.6, 0.6, 0.55), None, soft=True)
    for x, y, a, name, tint in ((0, 1.75, 0, "chesterfield", (1, 1, 1)), (0, -1.75, 180, "chesterfield", (1, 1, 1)), (-2.35, 0.55, 100, "arm_chair", (0.75, 0.6, 0.5)), (-2.35, -0.65, 78, "arm_chair", (0.75, 0.6, 0.5)), (2.4, 0, -92, "club_chair", (0.6, 0.42, 0.32))):
        seat(middle, props, name, x, y, a, tint)
    p.shining(middle.placed((0.1, 0.05, 0.56), 20), props("tall_candles"), CANDLE, 5)
    middle.lamp((0.1, 0.05, 1.45), CANDLE, 20, 0.05)
    for k in range(5):
        p.glass(middle.placed((dice.uniform(-0.45, 0.45), dice.uniform(-0.45, 0.45), 0.56)), dice)
    # A long bench of leather along the right wall.
    right = kit.placed((x1, y1, IN), -90)
    bench(right, 0.6, 7.4, dice)
    for k in range(3):
        x = 1.7 + k * 2.3
        table(right, props, x, -1.12, 0, 0, "tea_table", "chinese_stool", (0,), 0.78, 0.36)
        p.shining(right.placed((x + 0.1, -1.1, 0.5)), props("oil_lamp"), CANDLE, 6)
        right.lamp((x + 0.1, -1.1, 0.96), CANDLE, 12, 0.04)
        frame_ = ("rich_frame", "gold_frame", "plain_frame")[k]
        p.picture(right.placed((x, 0, 2.05), scale=1.5), props(frame_), {"rich_frame": (0.40, 0.50), "gold_frame": (0.54, 0.40), "plain_frame": (0.27, 0.38)}[frame_], p.cover_uv(k + 1))
        right.lamp((x, -0.35, 2.75), WARM, 16, 0.05, aim=(0, 0.35, -1), cone=110)
    right.placed((9.2, -0.30, 0)).model(props("chinese_cabinet"))
    right.solid((8.5, -0.62, 0), (9.9, 0, 2.87), None, soft=True)
    # The corner with the porcelain, lit in green.
    north = kit.placed((x0, y1, IN))
    cabinet(north.placed((3.55, 0, 0)), props, dice)
    north.placed((1.4, -0.36, 0)).model(props("commode"))
    north.solid((0.2, -0.75, 0), (2.6, 0, 1.1), None, soft=True)
    p.picture(north.placed((1.4, 0, 2.35), scale=1.8), props("gold_frame"), (0.54, 0.40), p.cover_uv(2))
    for k, name in enumerate(("antique_vase", "blue_vase", "green_vase")):
        north.placed((0.72 + 0.68 * k, -0.36, 1.11), scale=1.15).model(props(name))
        if k != 1:
            flowers(north.placed((0.72 + 0.68 * k, -0.36, 1.11 + 0.45)), dice)
    seat(north, props, "chinese_sofa", 5.7, -0.62, 0, (1, 1, 1))
    p.mural(north.placed((5.7, 0, 2.25)), 1, 1.9, 1.9, (0.85, 0.85, 0.85))
    north.lamp((5.7, -0.9, 3.2), WARM, 30, 0.05, aim=(0, 0.6, -1), cone=110)
    north.placed((7.65, -0.45, 0), 0).model(props("screen"), tint=(0.9, 0.7, 0.6))
    north.solid((7.0, -0.6, 0), (8.3, -0.2, 1.6), None, soft=True)
    p.urn(north.placed((12.4, -0.55, 0)), props, "pachira", 1.05)
    p.urn(kit.placed((x0 + 0.5, 20.9, IN)), props, "ficus", 1.2)
    # Between the doors to the garden.
    south = kit.placed((x1, y0, IN), 180)
    seat(south, props, "chinese_armchair", 7.65, -0.55, 0, (1, 1, 1))
    seat(south, props, "chinese_armchair", 11.6, -0.6, 20, (1, 1, 1))
    table(south, props, 12.35, -0.75, 0, 0, "side_table", "chinese_stool", (), 0.6, 0.2)
    p.shining(south.placed((12.35, -0.75, 0.76)), props("oil_lamp"), CANDLE, 6)
    south.lamp((12.35, -0.75, 1.25), CANDLE, 14, 0.04)
    south.placed((3.65, -0.32, 0)).model(props("console_table"))
    south.solid((2.6, -0.55, 0), (4.7, 0, 0.8), None, soft=True)
    south.placed((3.1, -0.3, 0.80), 20).model(props("bust"))
    south.placed((4.1, -0.3, 0.80), scale=1.2).model(props("tall_vase"))
    flowers(south.placed((4.1, -0.3, 1.6)), dice)
    p.skirt(kit, (x1, y0), (x0, y0), IN, IN + 0.78, "panel", [(4.75, 6.55), (8.75, 10.55)])
    p.skirt(kit, (x1, y1), (x1, y0), IN, IN + 1.0, "panel", tint=(0.8, 0.45, 0.35))
    p.skirt(kit, (x0, y1), (x1, y1), IN, IN + 1.0, "panel", [(8.35, 11.25)], tint=(0.8, 0.45, 0.35))
    p.skirt(kit, (x0, y0), (x0, y1), IN, IN + 1.0, "panel", [(2.05, 4.55), (6.85, 9.35)], tint=(0.8, 0.45, 0.35))


def seat(kit, props, name, x, y, degrees, tint=(1, 1, 1)):
    own = kit.placed((x, y, 0), degrees)
    prop = props(name)
    own.model(prop, tint)
    lo, hi = prop.low, prop.high
    own.solid((lo[0] + 0.05, lo[1] + 0.08, 0), (hi[0] - 0.05, hi[1] - 0.05, 0.46), None, soft=True)
    own.solid((lo[0] + 0.05, hi[1] - 0.25, 0), (hi[0] - 0.05, hi[1] - 0.03, min(hi[2], 1.0)), None, soft=True)
    guests(own, prop)


def bench(kit, a, b, dice, material="leather", tint=(1.6, 1.2, 1.0), high=0.46, back=0.98):
    """Buttoned leather along a wall, from `a` to `b`."""
    kit.box((a, -0.62, 0.08), (b, -0.02, high - 0.13), "panel", fine=0.6, skip="dn", tint=(0.6, 0.45, 0.4))
    count = max(1, round((b - a) / 0.75))
    w = (b - a) / count
    for k in range(count):
        x = a + k * w
        if k % 3 != 2:
            kit.person((x + 0.5 * w, -0.34, high), "sit", 180, 0.5)
        kit.box((x + 0.004, -0.66, high - 0.13), (x + w - 0.004, -0.10, high), material, tint, bevel=0.035, fine=0.35)

        def padded(s, t, x=x):
            u, v = s * 3 * math.pi, t * 2 * math.pi
            deep = 0.030 * np.abs(np.sin(u)) ** 0.6 * np.abs(np.sin(v)) ** 0.6
            return x + 0.004 + s * (w - 0.008), -0.13 - deep - 0.02 * np.sin(np.pi * np.clip(t, 0, 1)), high - 0.02 + t * (back - high)

        kit.surface(padded, 12, 8, material, tint)
    kit.box((a, -0.16, back - 0.02), (b, -0.02, back + 0.03), "counter", bevel=0.012, fine=0.7, skip="n")
    kit.solid((a, -0.64, 0), (b, 0, high), None, soft=True)
    kit.solid((a, -0.16, 0), (b, 0, back), None, soft=True)


def cabinet(kit, props, dice):
    """Shelves with porcelain, lit from inside."""
    wide, high, deep = 1.5, 2.6, 0.42
    kit.box((-wide / 2, -0.02, 0), (wide / 2, 0, high), "lacquer_green", fine=0.35)
    for x in (-wide / 2, wide / 2 - 0.05):
        kit.box((x, -deep, 0), (x + 0.05, 0, high), "lacquer", bevel=0.008, fine=0.6)
    kit.box((-wide / 2 - 0.05, -deep - 0.05, high), (wide / 2 + 0.05, 0, high + 0.12), "lacquer", bevel=0.02)
    kit.box((-wide / 2, -deep, 0.0), (wide / 2, 0, 0.62), "lacquer", bevel=0.01, fine=0.16)
    for k in range(5):
        z = 0.62 + k * 0.40
        kit.box((-wide / 2, -deep + 0.03, z - 0.02), (wide / 2, 0, z), "lacquer", fine=0.5)
        if k < 5:
            for j in range(6):
                name = ("ceramic_vase", "blue_vase", "green_vase", "goblet", "brass_vase")[dice.randrange(5)]
                size = 0.30 / props(name).size[2]
                kit.placed((-0.60 + j * 0.24, -0.20, z), dice.uniform(0, 360), scale=min(1.0, size) * dice.uniform(0.75, 1.0)).model(props(name))
        kit.lamp((0, -0.30, z + 0.36), GREEN, 7, 0.03, size=(1.2, 0.03), aim=(0, 0.3, -1))
        kit.quad([(-0.62, -0.38, z + 0.375), (0.62, -0.38, z + 0.375), (0.62, -0.36, z + 0.375), (-0.62, -0.36, z + 0.375)][::-1], "glow", tint=np.array(GREEN) * 3)
    kit.solid((-wide / 2, -deep, 0), (wide / 2, 0, high), None, soft=True)


def flowers(kit, dice, colour=((0.70, 0.10, 0.20), (0.75, 0.30, 0.36), (0.62, 0.06, 0.10))):
    """Blossoms on bare twigs."""
    for k in range(7):
        a, tilt = dice.uniform(0, TAU), dice.uniform(0.15, 0.7)
        long = dice.uniform(0.28, 0.55)
        way = vec(math.cos(a) * math.sin(tilt), math.sin(a) * math.sin(tilt), math.cos(tilt))
        bend = vec(-way[1], way[0], 0) * dice.uniform(-0.1, 0.1)
        points = [way * long * t + bend * t * t for t in np.linspace(-0.1, 1, 5)]
        kit.tube(points, np.linspace(0.005, 0.002, 5), "soil", sides=3)
        for t in np.linspace(0.45, 1.0, 5):
            at = way * long * t + bend * t * t + np.array([dice.uniform(-0.03, 0.03) for _ in range(3)])
            own = kit.placed(at, dice.uniform(0, 360), dice.uniform(-60, 60))
            tone = colour[dice.randrange(len(colour))]
            for j in range(5):
                b = TAU * j / 5
                own.quad([(0, 0, 0), (0.026 * math.cos(b - 0.5), 0.026 * math.sin(b - 0.5), 0.008), (0.036 * math.cos(b), 0.036 * math.sin(b), 0.014), (0.026 * math.cos(b + 0.5), 0.026 * math.sin(b + 0.5), 0.008)], "white", tone)


def stair_hall(kit, props):
    R = Rooms
    kit.heap.room = R.STAIRS
    dice = random.Random(51)
    x0, x1 = 11.75, RIGHT - 0.3
    y0 = 34.2 - 23 * 0.28
    p.stairs(kit, x0, x1, y0, IN, UP, 24, 0.28, "counter", "star_tiles")
    # The side of the stairs, and what is below them.
    n = 23
    tread, rise = 0.28, (UP - IN) / 24
    kit.patch((x0, y0 + n * tread, IN), (0, -1, 0), (0, 0, 1), n * tread, UP - IN - rise, "panel", outline=[[(0, 0), (n * tread, 0), (n * tread, rise), (0, UP - IN - rise)]])
    for k in range(n):
        y, z = y0 + k * tread, IN + (k + 1) * rise
        kit.quad([(x0 - 0.001, y + tread, z - rise), (x0 - 0.001, y, z - rise), (x0 - 0.001, y, z), (x0 - 0.001, y + tread, z)], "panel")
    kit.solid((x0, 31.0, IN), (x1, 34.2, IN + 1.9), None)
    for k in range(0, 21, 3):
        kit.solid((x0, y0 + k * tread, IN), (x0 + 0.06, y0 + (k + 3) * tread, IN + (k + 0.4) * rise), None)
    kit.patch((x1, y0 + n * tread, IN), (-1, 0, 0), (0, 0, 1), x1 - x0, UP - IN - 0.02, "panel")
    p.balustrade(kit, (x0 - 0.04, y0), (x0 - 0.04, y0 + 23 * tread), IN + rise, 0.98, rise=UP - IN - rise, gap=0.28)
    p.newel(kit, x0 - 0.04, y0 - 0.02, IN)
    p.shining(kit.placed((x0 - 0.04, y0 - 0.02, IN + 1.28), scale=0.7), props("wood_lantern"), CANDLE, 5)
    kit.lamp((x0 - 0.04, y0 - 0.02, IN + 1.75), CANDLE, 14, 0.05)
    # A red runner with rods on the steps.
    for k in range(24):
        y, z = y0 + k * tread, IN + k * rise
        m0, m1 = x0 + 0.28, x1 - 0.28
        kit.quad([(m0, y - 0.004, z), (m1, y - 0.004, z), (m1, y - 0.004, z + rise), (m0, y - 0.004, z + rise)], "rugs", (0.9, 0.7, 0.7), [(0.06, 0.4), (0.44, 0.4), (0.44, 0.44), (0.06, 0.44)])
        if k < 23:
            kit.quad([(m0, y - 0.03, z + rise + 0.005), (m1, y - 0.03, z + rise + 0.005), (m1, y + tread, z + rise + 0.005), (m0, y + tread, z + rise + 0.005)], "rugs", (0.9, 0.7, 0.7), [(0.06, 0.4), (0.44, 0.4), (0.44, 0.48), (0.06, 0.48)])
            kit.rod((m0 - 0.05, y + tread - 0.012, z + rise + 0.02), (m1 + 0.05, y + tread - 0.012, z + rise + 0.02), 0.006, "brass", sides=5)
    # Pictures up the wall, and lamps.
    wall_ = kit.placed((x1, 34.2, 0), -90)
    for k in range(7):
        t = (k + 0.5) / 7
        y = 6.3 * (1 - t)
        z = IN + 1.75 + (UP - IN) * t
        if k % 2:
            own = wall_.placed((y, 0, z))
            p.picture(own, None, (0.60, 0.90), p.poster_uv((k * 3) % 8))
            poster_frame(own, 0.60, 0.90, "gold")
        else:
            p.picture(wall_.placed((y, 0, z), scale=1.25), props("gold_frame"), (0.54, 0.40), p.cover_uv(k // 2 % 4))
    for y, z in ((29.6, 3.6), (33.0, 5.9)):
        p.shining(kit.placed((x1, y, z), -90, scale=1.3), props("wall_lamp"), WARM, 7)
        kit.lamp((x1 - 0.32, y, z), WARM, 34, 0.08)
    # The telephone that nobody answers, and other things along the walls.
    west = kit.placed((SIDE + 0.2, DEEP + 0.2, IN), 90)
    west.placed((1.35, -0.02, 1.45), scale=1.25).model(props("telephone_clock"))
    west.placed((7.1, -0.3, 0)).model(props("tall_cabinet"), tint=(0.8, 0.8, 0.75))
    west.solid((6.6, -0.65, 0), (7.6, 0, 2.5), None, soft=True)
    west.placed((9.0, -0.30, 0)).model(props("drawers"), tint=(0.8, 0.7, 0.62))
    west.solid((8.2, -0.75, 0), (9.85, 0, 1.09), None, soft=True)
    west.placed((8.55, -0.35, 1.09), 8, scale=1.0).model(props("payphone"))
    west.placed((9.45, -0.35, 1.09), scale=1.0).model(props("antique_vase"))
    flowers(west.placed((9.45, -0.35, 1.5)), dice)
    p.picture(west.placed((9.0, 0, 2.35), scale=1.4), props("rich_frame"), (0.40, 0.50), p.cover_uv(3))
    west.lamp((9.0, -0.4, 3.1), WARM, 20, 0.05, aim=(0, 0.3, -1), cone=110)
    p.skirt(kit, (SIDE + 0.2, DEEP + 0.2), (SIDE + 0.2, 37.4), IN, IN + 1.0, "wood", [(2.4, 5.2)], tint=(0.9, 0.5, 0.4))
    north = kit.placed((SIDE + 0.2, 37.4, IN))
    p.sign(north.placed((1.15, 0, 2.62)), "toilet", 0.75, 0.375)
    north.lamp((1.15, -0.3, 3.1), WARM, 12, 0.04, aim=(0, 0.3, -1), cone=100)
    seat(north, props, "green_chair", 2.75, -0.5, 0)
    seat(north, props, "barber_chair", 4.6, -0.75, 25, (0.9, 0.7, 0.65))
    p.picture(north.placed((3.6, 0, 2.0)), None, (0.9, 1.35), p.poster_uv(5))
    poster_frame(north.placed((3.6, 0, 2.0)), 0.9, 1.35, "gold")
    p.hang(kit, props("lantern_ring"), (9.2, 30.2, UNDER), 0.35, 1.35, 0, power=120, glow=6)
    p.hang(kit, props("chinese_lamp"), (9.2, 35.0, UNDER), 0.2, 1.1, 0, power=80, glow=4)
    p.rug(kit, 9.2, 30.3, IN, 2.4, 5.0, 0, 0)
    # Suitcases below the stairs, as in a waiting room.
    for x, y, z, a, name in ((11.35, 31.9, 0.0, 90, "suitcase"), (11.38, 32.8, 0.0, 95, "suitcase_2")):
        kit.placed((x, y, IN + z), a).model(props(name), tint=(0.9, 0.75, 0.65))
    kit.placed((11.3, 33.7, IN), 80).model(props("crate"))


def mirror_room(kit, props):
    """Where one washes hands, between mirrors and tiles."""
    R = Rooms
    kit.heap.room = R.MIRRORS
    x0, x1, y0, y1 = SIDE + 0.2, RIGHT - 0.3, 37.6, BACK - 0.3
    north = kit.placed((x0, y1, IN))
    for k in range(3):
        x = 1.2 + k * 1.95
        north.box((x - 0.75, -0.55, 0.78), (x + 0.75, 0, 0.86), "mosaic", bevel=0.012, fine=0.5)
        north.box((x - 0.70, -0.48, 0.0), (x + 0.70, 0, 0.78), "wood", bevel=0.01, fine=0.5, skip="dn", tint=(0.6, 0.35, 0.28))
        north.placed((x, -0.28, 0.80)).lathe([(0.02, 0.0), (0.17, 0.02), (0.24, 0.12), (0.25, 0.14), (0.22, 0.12), (0.15, 0.03), (0.0, 0.015)], "copper", sides=18, smooth=50)
        north.tube([(x, -0.06, 0.86), (x, -0.06, 1.12), (x, -0.12, 1.18), (x, -0.22, 1.14)], 0.012, "brass", sides=6)
        glassy(north.placed((x, -0.03, 1.75)), 1.1, 1.3)
        poster_frame(north.placed((x, -0.0, 1.75)), 1.1, 1.3, "gold", 0.06, 0.09)
        for s in (-1, 1):
            for j in range(4):
                p.bulb(north, (x + s * 0.64, -0.08, 1.25 + 0.33 * j), WHITE, 0.035, 6, socket=False)
            north.lamp((x + s * 0.60, -0.18, 1.75), WHITE, 16, 0.12)
        north.solid((x - 0.75, -0.55, 0), (x + 0.75, 0, 0.86), None, soft=True)
        if k < 2:
            north.person((x + 0.05, -0.86, 0), "mirror", 0)
    # Doors that are locked.
    east = kit.placed((x1, y1, IN), -90)
    for k in range(3):
        x = 0.8 + k * 1.4
        east.box((x - 0.42, -0.04, 0.02), (x + 0.42, 0, 2.05), "green_planks", bevel=0.01, fine=0.17, skip="n", spin=True)
        poster_frame(east.placed((x, 0, 1.03)), 0.86, 2.06, "beam", 0.06, 0.07)
        east.placed((x + 0.32, -0.06, 1.0)).ball((0, 0, 0), 0.028, "brass", sides=8)
        p.shining(east.placed((x, 0, 2.45)), props("sconce"), RED, 7)
        east.lamp((x, -0.24, 2.5), RED, 14, 0.05)
    west = kit.placed((x0, y0, IN), 90)
    p.mural(west.placed((2.3, 0, 1.7)), 0, 2.3, 2.3)
    p.hang(kit, props("glass_chandelier"), (10.0, 40.0, UNDER), 0.2, 1.3, 0, power=70, glow=5)
    p.urn(kit.placed((x1 - 0.45, y0 + 0.45, IN)), props, "calathea", 1.6)


def dance_hall(kit, props):
    """Two storeys high under an open roof, with a gallery, a stage and a ball of mirrors."""
    R = Rooms
    kit.heap.room = R.HALL
    dice = random.Random(61)
    x0, x1, y0, y1 = LEFT + 0.3, SIDE - 0.2, DEEP + 0.2, BACK - 0.3
    rise = (HALL_HIGH - EAVES) / (RIDGE_Y - DEEP)
    # The timber of the roof.
    for k in range(6):
        x = x0 + 1.6 + k * (x1 - x0 - 3.2) / 5
        kit.box((x - 0.13, y0, EAVES - 0.10), (x + 0.13, y1, EAVES + 0.22), "beam", bevel=0.02, fine=0.8, skip="sn", spin=True)
        kit.box((x - 0.11, RIDGE_Y - 0.11, EAVES + 0.22), (x + 0.11, RIDGE_Y + 0.11, HALL_HIGH - 0.1), "beam", bevel=0.015, fine=0.8, skip="du", spin=True)
        for s in (-1, 1):
            foot = RIDGE_Y + s * (RIDGE_Y - y0)
            kit.beam((x, foot, EAVES + 0.12), (x, RIDGE_Y, HALL_HIGH - 0.12), 0.18, 0.24, "beam", bevel=0.015)
            kit.beam((x, RIDGE_Y + s * 0.1, EAVES + 1.2), (x, RIDGE_Y + s * 3.0, EAVES + 1.2 + (HALL_HIGH - EAVES - 1.2) * 0.36), 0.14, 0.16, "beam")
    for s in (-1, 1):
        for t in (0.3, 0.6, 0.88):
            y = RIDGE_Y + s * (RIDGE_Y - y0) * (1 - t)
            z = EAVES + 0.2 * rise + (HALL_HIGH - EAVES) * t - 0.12
            kit.box((x0, y - 0.07, z - 0.16), (x1, y + 0.07, z), "beam", bevel=0.01, fine=0.9, skip="we", spin=True)
    # What carries the gallery.
    for x in (-10.86, -7.3, -3.7, -0.1, 3.5):
        p.post(kit, x, 28.86, IN, UP - 0.34, 0.24)
        kit.box((x - 0.10, 28.76, UP + 0.02), (x + 0.10, 28.96, EAVES + 0.3), "beam", bevel=0.015, fine=0.7, skip="du", spin=True) if x < -10 else None
    for y in (32.2, 35.6, 39.0):
        p.post(kit, -10.86, y, IN, UP - 0.34, 0.24)
    p.balustrade(kit, (-10.86, 28.86), (x1, 28.86), UP, 1.02)
    p.balustrade(kit, (-10.86, y1), (-10.86, 28.86), UP, 1.02)
    p.newel(kit, -10.86, 28.86, UP)
    # The stage at the back.
    sx0, sx1, sy = -6.9, 0.3, 38.7
    top = IN + 0.62
    p.floor(kit, sx0, sy, sx1, y1, top, "dark_floor", finer=1.5)
    kit.solid((sx0, sy, IN), (sx1, y1, top), None)
    kit.box((sx0, sy, IN), (sx1, sy + 0.05, top - 0.02), "tin", fine=0.5, skip="dn")
    kit.box((sx0 - 0.02, sy - 0.05, top - 0.07), (sx1 + 0.02, sy + 0.06, top + 0.004), "counter", bevel=0.012, fine=0.7)
    for x in (sx0, sx1):
        a, b = ((sx0, y1), (sx0, sy)) if x == sx0 else ((sx1, sy), (sx1, y1))
        p.skirt(kit, a, b, IN, top, "tin", rail=None)
    kit.quad([(sx0 + 0.05, sy - 0.052, top - 0.09), (sx1 - 0.05, sy - 0.052, top - 0.09), (sx1 - 0.05, sy - 0.02, top - 0.09), (sx0 + 0.05, sy - 0.02, top - 0.09)][::-1], "glow", tint=np.array(PINK) * 3)
    for k in range(6):
        kit.lamp((sx0 + (k + 0.5) * (sx1 - sx0) / 6, sy - 0.07, top - 0.12), PINK, 24, 0.03, size=(1.1, 0.03), aim=(0, -0.3, -1))
    for k in range(3):
        kit.box((sx1 + 0.02, 40.2, IN), (sx1 + 0.02 + 0.28 * (3 - k), 41.4, IN + 0.155 * (k + 1)), "counter", bevel=0.01, fine=0.6, skip="dw")
    kit.solid((sx1, 40.2, IN), (sx1 + 0.3, 41.4, IN + 0.46), None)
    kit.solid((sx1 + 0.3, 40.2, IN), (sx1 + 0.6, 41.4, IN + 0.30), None)
    kit.solid((sx1 + 0.6, 40.2, IN), (sx1 + 0.9, 41.4, IN + 0.15), None)
    desk(kit.placed((-3.3, 39.75, top)), props, dice)
    kit.person((-3.3, 40.42, top), "dj", 180)
    hall_walls(kit, props, dice, x0, x1, y0, y1)
    stage_wall(kit, props, dice, sx0, sx1, y1, top)
    dancers(kit)
    # Loudspeakers on both sides.
    for x in (sx0 - 0.75, sx1 + 1.0):
        y = 39.0
        own = kit.placed((x, y, IN), 12 if x < -4 else -12)
        p.speaker(own, 1.1, 1.15, 0.8, 1)
        p.speaker(own.placed((0, 0.02, 1.16)), 1.1, 1.15, 0.8, 1)
        p.speaker(own.placed((0, 0.04, 2.32)), 0.8, 1.0, 0.6, 2)
    # The ball of mirrors, and lamps on a frame of steel around it.
    bx, by = -2.9, 34.0
    p.disco_ball(kit, (bx, by, 6.55), 0.52)
    kit.rod((bx, by, 7.1), (bx, by, EAVES + 0.1), 0.012, "steel", sides=5)
    truss(kit, bx, by, 4.2, 3.2, 6.9)
    for k, (dx, dy) in enumerate(((-4.2, -3.2), (0, -3.2), (4.2, -3.2), (-4.2, 3.2), (0, 3.2), (4.2, 3.2))):
        kit.heap.heads.append((bx + dx, by + dy, 6.55))
        own = kit.placed((bx + dx, by + dy, 6.70))
        own.lathe([(0.0, -0.30), (0.10, -0.28), (0.13, -0.12), (0.10, 0.0), (0.0, 0.0)], "black_iron", sides=10)
        own.rod((0, 0, 0), (0, 0, 0.2), 0.02, "black_iron", sides=5)
    # Lamps that wash over the floor in turn: these are baked in white, and coloured later.
    for group, places in (("wash_a", ((-4.2, -1.6), (4.2, -1.6), (-4.2, 1.6), (4.2, 1.6))), ("wash_b", ((-2.1, -3.2), (2.1, -3.2), (-2.1, 3.2), (2.1, 3.2)))):
        for dx, dy in places:
            at = (bx + dx, by + dy, 6.75)
            aim = (bx + dx * 0.35, by + dy * 0.35, IN)
            p.spot(kit, at, aim, WHITE, 0, glow=1.5)
            kit.lamp(np.array(at) + (0, 0, -0.25), (1, 1, 1), 2400, 0.06, aim=np.array(aim) - at, cone=78, blend=0.7, group=group)
    # Chandeliers above the edge of the floor.
    for x, y in ((-8.9, 31.2), (-8.9, 36.9), (3.2, 31.2), (3.2, 36.9)):
        p.hang(kit, props("glass_chandelier"), (x, y, EAVES - 0.1), 1.6, 1.8, dice.uniform(0, 90), power=90, glow=5, colour=AMBER)
    for x, y in ((-6.0, 27.5), (-0.6, 27.5), (4.6, 27.5)):
        p.hang(kit, props("candle_chandelier"), (x, y, UP - 0.3), 0.1, 0.85, power=46, glow=1.2)
        p.hang(kit, props("chinese_lamp"), (x, y, EAVES + 1.0), 0.9, 1.3, power=70, glow=4)
    # A second bar on the right.
    east = kit.placed((x1, 38.3, IN), -90)
    p.counter(east.placed((0.4, -1.9, 0)), 4.9, 0.62, 1.12, "tin", lit=PINK, power=32)
    east.box((0.3, -0.5, 0), (5.4, 0, 0.92), "panel", fine=0.6, skip="dn")
    east.solid((0.3, -0.5, 0), (5.4, 0, 3.0), None)
    east.person((2.6, -0.92, 0), "serve", 180, 1.6)
    for k in range(5):
        for row in range(3):
            p.shelf_box(east, 0.35 + k, 1.15 + row * 0.58, 1.33 + k, 1.71 + row * 0.58, dice, light=(AMBER, PINK, WARM)[(k + row) % 3], power=5.5)
    strokes, wide = p.letters("BAR", 0.62)
    p.neon(east.placed((2.85 - wide / 2, -0.12, 3.05)), strokes, PINK, 0.014, 9)
    east.lamp((2.85, -0.45, 3.3), PINK, 50, 0.1)
    for k in range(4):
        x = 0.95 + k * 1.1
        east.placed((x, -2.35, 0), dice.uniform(0, 360)).model(props("metal_stool"))
        east.solid((x - 0.17, -2.52, 0), (x + 0.17, -2.18, 0.86), None, soft=True)
        east.person((x, -2.38, props("metal_stool").size[2]), "stool", 0)
        if k in (0, 2):
            east.person((x + 0.55, -2.30, 0), "lean", 8 if k else -6)
        own = east.placed((x + 0.4, -1.6, 1.12))
        p.glass(own, dice)
        if k % 2:
            p.shining(own.placed((0.25, 0.1, 0)), props("candles"), CANDLE, 5)
            own.lamp((0.25, 0.1, 0.45), CANDLE, 6, 0.03)
    # Seats below the gallery on the left.
    west = kit.placed((x0, 29.4, IN), 90)
    for k in range(3):
        a = 0.3 + k * 4.1
        bench(west, a, a + 3.0, dice, "red_leather", (1, 1, 1))
        table(west, props, a + 0.8, -1.15, 0, 0, "cafe_table", "metal_stool", (0,), 0.75, 0.3)
        table(west, props, a + 2.2, -1.15, 0, 0, "cafe_table", "metal_stool", (0,), 0.75, 0.3)
        for s in (0.8, 2.2):
            p.shining(west.placed((a + s, -1.15, 0.75)), props("oil_lamp"), CANDLE, 6)
            west.lamp((a + s, -1.15, 1.22), CANDLE, 9, 0.04)
        own = west.placed((a + 1.5, 0, 2.15))
        p.picture(own, None, (0.9, 1.35), p.poster_uv((2 * k + 1) % 8))
        poster_frame(own, 0.9, 1.35, "gold")
        for s in (-1, 1):
            p.shining(own.placed((s * 0.85, 0, 0.1)), props("sconce"), RED, 8)
            own.lamp((s * 0.85, -0.22, 0.2), RED, 22, 0.05)
    p.skirt(kit, (x0, y0), (x0, y1), IN, IN + 1.1, "tin")
    p.skirt(kit, (x1, y0), (x0, y0), IN, IN + 1.1, "tin", [(12.6, 16.1)])
    south = kit.placed((x1, y0, IN), 180)
    for x, which in ((2.0, 3), (4.4, 6), (6.8, 2), (9.2, 0)):
        own = south.placed((x, 0, 2.3))
        p.picture(own, None, (1.0, 1.5), p.poster_uv(which))
        poster_frame(own, 1.0, 1.5)
        own.lamp((0, -0.45, 1.15), WARM, 24, 0.05, aim=(0, 0.4, -1), cone=110)
    arch_bulbs(south, 12.8, 16.0, 2.3, 3.3, RED)
    # Tables to stand at.
    for x, y in ((-1.9, 27.7), (1.8, 27.8), (-9.4, 30.5), (4.6, 30.0)):
        kit.placed((x, y, IN)).model(props("barrel"), tint=(0.8, 0.7, 0.6))
        kit.solid((x - 0.33, y - 0.33, IN), (x + 0.33, y + 0.33, IN + 0.87), None, soft=True)
        for a in (dice.uniform(0, 60), dice.uniform(150, 210)):
            kit.person((x + 0.68 * math.sin(math.radians(a)), y - 0.68 * math.cos(math.radians(a)), IN), "talk", a)
        p.shining(kit.placed((x + 0.1, y, IN + 0.87)), props("brass_lantern"), CANDLE, 5)
        kit.lamp((x + 0.1, y, IN + 1.1), CANDLE, 9, 0.04)
        for k in range(3):
            p.glass(kit.placed((x + dice.uniform(-0.2, 0.2), y + dice.uniform(-0.2, 0.2), IN + 0.87)), dice)
    # On the gallery: seats along the wall, and books below the roof.
    gallery = kit.placed((x0, 29.6, UP), 90)
    for k in range(3):
        a = 0.4 + 4.0 * k
        seat(gallery, props, "red_sofa", a + 0.9, -0.5, 0)
        gallery.placed((a + 2.35, -0.45, 0)).model(props("side_table"))
        p.shining(gallery.placed((a + 2.35, -0.45, 0.76)), props("oil_lamp"), CANDLE, 6)
        gallery.lamp((a + 2.35, -0.45, 1.25), CANDLE, 14, 0.04)
        p.picture(gallery.placed((a + 0.9, 0, 1.85), scale=1.5), props("gold_frame"), (0.54, 0.40), p.cover_uv(k))
    # Some lean on the railing and look down at those who dance.
    for x, a in ((-8.6, -10), (-7.9, 14), (-3.0, 4), (1.3, 12), (2.1, -14)):
        kit.person((x, 28.86 - 0.42, UP), "lean", a, 1.045)
    for y, a in ((31.0, -80), (36.6, -98)):
        kit.person((-10.86 - 0.42, y, UP), "lean", a, 1.045)
    gallery.box((0.2, -0.32, 2.75), (12.4, 0, 3.55), "books", fine=0.8, skip="dn", shift=vec(0, 0, 0.0))
    gallery.box((0.2, -0.36, 2.70), (12.4, 0, 2.75), "beam", bevel=0.008, fine=0.8)


def dancers(kit):
    """Who dances: three couples, small rings of friends, and some who dance for the DJ."""
    # A couple needs a good metre and a half to all sides.
    for x, y, a in ((1.7, 34.7, 40), (-7.9, 35.4, 200), (-3.7, 29.9, 110)):
        kit.person((x, y, IN), "pair", a)
    dice = random.Random(66)
    for x, y, count, r, ahead in ((-5.6, 32.9, 4, 0.74, False), (-1.2, 32.5, 3, 0.66, False), (-4.4, 36.7, 3, 0.80, True), (-0.9, 36.9, 4, 0.92, True),
                                  (2.2, 31.4, 3, 0.68, False), (-2.9, 34.6, 2, 0.42, True)):
        first = dice.uniform(0, 360)
        for k in range(count):
            a = first + 360 * k / count + dice.uniform(-14, 14)
            at = (x + r * math.sin(math.radians(a)), y - r * math.cos(math.radians(a)), IN)
            kit.person(at, "dance", dice.uniform(-25, 25) if ahead else a + dice.uniform(-22, 22))


def hall_walls(kit, props, dice, x0, x1, y0, y1):
    """Dark posts from the floor to the roof, and between them old gold, peeling paint and
    pressed tin."""
    east, north, south = kit.placed((x1, y1, 0), -90), kit.placed((x0, y1, 0)), kit.placed((x1, y0, UP), 180)
    ledge, roof = UP - 0.22, EAVES - 0.12
    for own, posts, beams in ((east, (0.0, 3.62, 9.42, 13.16), ((0.0, 13.3),)), (north, (2.42, 6.02, 13.52, 19.52), ((2.42, 6.2), (13.52, 19.7)))):
        for x in posts:
            own.box((x, -0.13, IN), (x + 0.18, 0, roof), "beam", bevel=0.014, fine=0.6, skip="nd", spin=True)
            own.box((x - 0.03, -0.17, IN), (x + 0.21, 0, IN + 0.20), "stone", bevel=0.02, fine=0.6, skip="nd")
            own.box((x - 0.04, -0.18, ledge - 0.20), (x + 0.22, 0, ledge - 0.02), "beam", bevel=0.02, fine=0.6, skip="n", spin=True)
            own.box((x - 0.04, -0.18, roof - 0.20), (x + 0.22, 0, roof), "beam", bevel=0.02, fine=0.6, skip="n", spin=True)
        for a, b in beams:
            own.box((a, -0.15, ledge - 0.04), (b, 0, ledge + 0.16), "beam", bevel=0.014, fine=0.7, skip="n", spin=False)
            own.box((a, -0.11, roof - 0.02), (b, 0, roof + 0.16), "beam", bevel=0.014, fine=0.7, skip="n", spin=False)
    for own, a, b, count, material in ((east, 0.18, 3.62, 2, "gilt"), (east, 3.80, 9.42, 4, "peeling"), (east, 9.60, 13.16, 2, "gilt"), (north, 2.60, 6.02, 2, "gilt"), (north, 13.70, 19.52, 4, "gilt")):
        p.panels(own, a, b, ledge + 0.32, roof - 0.62, count, material, dice)
        own.box((a, -0.03, roof - 0.60), (b, 0, roof - 0.03), "tin", fine=0.5, skip="n", shift=vec(0, 0, -(roof - 0.60)))
    for own, a, b, count in ((east, 0.18, 3.62, 2), (north, 2.60, 6.02, 2)):
        p.panels(own, a, b, IN + 1.24, ledge - 0.10, count, "gilt", dice)
    p.mural(north.placed((16.6, -0.02, 2.75)), 2, 2.7, 2.7, (0.9, 0.9, 0.9))
    north.lamp((16.6, -1.0, 4.1), WARM, 34, 0.06, aim=(0, 0.75, -1), cone=110)
    p.skirt(kit, (x1, y1), (x1, 38.75), IN, IN + 1.22, "tin")
    p.skirt(kit, (x1, 32.8), (x1, 31.7), IN, IN + 1.22, "tin")
    p.skirt(kit, (x0, y1), (-6.95, y1), IN, IN + 1.22, "tin")
    p.skirt(kit, (0.35, y1), (x1, y1), IN, IN + 1.22, "tin")
    # Lamps on the posts, high and low.
    for own, places in ((east, ((0.09, 2.3), (3.71, 5.9), (9.51, 5.9), (13.25, 5.9), (3.71, 2.5))), (north, ((2.51, 5.9), (6.11, 5.9), (13.61, 5.9), (19.61, 5.9), (13.61, 2.4), (19.61, 2.4)))):
        for x, z in places:
            p.shining(own.placed((x, -0.13, z), scale=1.15), props("sconce"), AMBER, 8)
            own.lamp((x, -0.42, z + 0.06), AMBER, 22, 0.06)
    # The wall behind the gallery: benches, posters, lamps.
    for a, b in ((1.4, 4.4), (7.0, 10.0)):
        bench(south, a, b, dice, "red_leather", (1, 1, 1))
    for x, which in ((2.1, 6), (3.7, 1), (5.7, 4), (7.7, 7), (9.3, 2)):
        own = south.placed((x, 0, 1.95))
        p.picture(own, None, (0.8, 1.2), p.poster_uv(which))
        poster_frame(own, 0.8, 1.2, "gold")
    for x in (2.9, 5.0, 6.5, 8.5, 11.2):
        p.shining(south.placed((x, 0, 2.15)), props("sconce"), AMBER, 8)
        south.lamp((x, -0.26, 2.22), AMBER, 16, 0.05)
    # What grows down from up there.
    rail = kit.placed((x1, 28.95, UP), 180)
    for k in range(17):
        p.creeper(rail, [(dice.uniform(0.2, 17.0), dice.uniform(-0.38, -0.05))], dice, 0.7, True)
    for own, a, b in ((north, 2.5, 6.1), (north, 13.6, 19.6), (east, 0.1, 3.6), (east, 9.5, 13.2)):
        for k in range(5):
            p.creeper(own, [(dice.uniform(a, b), roof + 0.1)], dice, 0.85, True)


def stage_wall(kit, props, dice, x0, x1, y, top):
    """Velvet from the roof to the boards, a screen with bulbs all around it, a name in
    neon, and old television sets piled up at both sides."""
    own = kit.placed((x0, y, 0))
    wide, high = x1 - x0, 7.75
    middle = 0.5 * wide
    p.curtain(own.placed((0, -0.06, top)), wide, high - top, folds=26, deep=0.11, seed=7)
    for s in (-1, 1):
        p.curtain(own.placed((0 if s < 0 else wide - 1.5, -0.42, top)), 1.5, high - top, folds=7, deep=0.13, tie=0.94 * s, seed=9 + s)
    p.curtain(own.placed((-0.1, -0.62, high - 0.92)), wide + 0.2, 1.0, folds=20, deep=0.10, seed=12)
    own.box((-0.1, -0.86, high - 0.96), (wide + 0.1, -0.66, high - 0.92), "gold", fine=0.6)
    own.box((-0.22, -0.98, high + 0.02), (wide + 0.22, 0, high + 0.30), "carved", fine=0.5, skip="n", shift=vec(0, 0, -high))
    for z in (high - 0.02, high + 0.30):
        own.box((-0.26, -1.03, z), (wide + 0.26, 0, z + 0.06), "beam", bevel=0.012, fine=0.7, skip="n", spin=False)
    for k in range(29):
        x = -0.12 + (wide + 0.24) * k / 28
        p.bulb(own, (x, -1.01, high + 0.17), AMBER, 0.036, 5, socket=False)
        if k % 4 == 2:
            own.lamp((x, -1.12, high + 0.15), AMBER, 16, 0.05)
    # The screen: a couple who dance.
    w, h, z = 3.3, 2.2, 3.05
    screen = own.placed((middle, -0.44, z))
    screen.quad([(-w / 2, 0, 0), (w / 2, 0, 0), (w / 2, 0, h), (-w / 2, 0, h)], "film", pictures=[(0, 0), (1, 0), (1, 1), (0, 1)], glow=1.5)
    screen.box((-w / 2 - 0.16, 0.01, -0.16), (w / 2 + 0.16, 0.10, h + 0.16), "black", skip="n")
    poster_frame(screen.placed((0, 0.0, h / 2)), w, h, "gold", 0.05, 0.05)
    screen.lamp((0, -0.10, h / 2), (1.0, 0.66, 0.42), 60, 0.1, size=(w * 0.9, h * 0.9), aim=(0, -1, 0))
    around = [(-w / 2 - 0.11 + (w + 0.22) * k / 14, zz) for zz in (-0.11, h + 0.11) for k in range(15)] + [(xx, h * (k + 0.5) / 8) for xx in (-w / 2 - 0.11, w / 2 + 0.11) for k in range(8)]
    for k, (x, zz) in enumerate(around):
        p.bulb(screen, (x, -0.02, zz), WARM, 0.032, 5, socket=False)
        if k % 6 == 3:
            screen.lamp((x, -0.12, zz), WARM, 12, 0.05)
    strokes, long = p.letters("SELVA", 0.66)
    p.neon(own.placed((middle - long / 2, -0.52, z + h + 0.40)), strokes, PINK, 0.017, 7)
    own.lamp((middle, -0.8, z + h + 0.7), PINK, 70, 0.1, size=(long, 0.5), aim=(0, -0.4, -1))
    # Piles of old sets, and plants between them.
    for s in (-1, 1):
        for k in range(2):
            x = middle + s * (2.55 + 0.78 * k)
            for row in range(3 - k):
                name = ("television", "small_television", "boombox", "television", "small_television")[(row + 2 * k + (s > 0)) % 5]
                size = min(1.4, 0.62 / props(name).size[0])
                foot = 0.04 + row * 0.64
                own.box((x - 0.37, -1.02, top + foot - 0.04), (x + 0.37, -0.56, top + foot), "beam", bevel=0.006, fine=0.6)
                own.box((x - 0.35, -0.60, top + foot), (x + 0.35, -0.57, top + foot + 0.60), "beam", skip="n", fine=0.6)
                own.placed((x, -0.80, top + foot), dice.uniform(-9, 9), scale=size).model(props(name))
        p.urn(own.placed((middle + s * 2.0, -0.75, top)), props, "pachira" if s < 0 else "calathea", 1.3)
        for k in range(5):
            p.creeper(own.placed((0, -0.95, 0)), [(middle + s * dice.uniform(2.9, 3.7), high + 0.08)], dice, 0.95, True)
        own.lamp((middle + s * 2.9, -1.5, top + 0.12), PINK, 60, 0.06, aim=(-0.12 * s, 0.35, 1), cone=110)
        own.lamp((middle + s * 1.2, -1.2, top + 0.12), AMBER, 40, 0.06, aim=(0, 0.42, 1), cone=110)
        own.lamp((middle + s * 2.7, -1.5, top + 1.6), GREEN, 24, 0.05, aim=(0, 0.5, -0.4), cone=130)


def truss(kit, x, y, half_x, half_y, z):
    """A frame of steel tubes that lamps hang from."""
    corners = [(x - half_x, y - half_y), (x + half_x, y - half_y), (x + half_x, y + half_y), (x - half_x, y + half_y)]
    r, w = 0.022, 0.13
    for a, b in zip(corners, corners[1:] + corners[:1]):
        a, b = np.array((*a, z)), np.array((*b, z))
        long = np.linalg.norm(b - a)
        way = (b - a) / long
        side = vec(-way[1], way[0], 0)
        lines = [side * w + vec(0, 0, 0), -side * w, vec(0, 0, 0.22)]
        for it in lines:
            kit.rod(a + it, b + it, r, "steel", sides=6, fine=1.5)
        n = int(long / 0.5)
        for k in range(n):
            p0, p1 = a + way * long * k / n, a + way * long * (k + 1) / n
            m = 0.5 * (p0 + p1)
            for it in lines[:2]:
                kit.rod(p0 + it, m + lines[2], 0.009, "steel", sides=3)
                kit.rod(m + lines[2], p1 + it, 0.009, "steel", sides=3)
    for a in corners:
        kit.rod((*a, z + 0.2), (*a, EAVES), 0.012, "steel", sides=4)


def desk(kit, props, dice):
    """Where the records turn, half grown over."""
    w = 2.6
    kit.box((-w / 2, -0.42, 0), (w / 2, -0.36, 1.02), "carved", fine=0.4, skip="d", shift=vec(w / 2 - 0.8, 0, 0.0))
    for s in (-1, 1):
        kit.box((s * w / 2 - 0.03, -0.42, 0), (s * w / 2 + 0.03, 0.38, 1.02), "beam", bevel=0.01, fine=0.5, skip="d", spin=True)
    kit.box((-w / 2 - 0.05, -0.47, 1.0), (w / 2 + 0.05, 0.40, 1.05), "counter", bevel=0.012, fine=0.5)
    kit.solid((-w / 2, -0.45, 0), (w / 2, 0.40, 1.05), None)
    u, v, du, dv = p.sign_uv("desk")
    kit.box((-0.95, -0.22, 1.05), (0.95, 0.20, 1.12), "black", skip="u", bevel=0.0)
    kit.quad([(-0.95, -0.22, 1.12), (0.95, -0.22, 1.12), (0.95, 0.20, 1.12), (-0.95, 0.20, 1.12)], "signs", pictures=[(u + du, v + dv), (u, v + dv), (u, v), (u + du, v)], glow=0.7)
    kit.quad([(-w / 2 + 0.05, -0.43, 0.97), (w / 2 - 0.05, -0.43, 0.97), (w / 2 - 0.05, -0.40, 0.97), (-w / 2 + 0.05, -0.40, 0.97)][::-1], "glow", tint=np.array(AMBER) * 3)
    kit.lamp((0, -0.47, 0.94), AMBER, 30, 0.03, size=(w, 0.03), aim=(0, -0.05, -1))
    p.shining(kit.placed((1.1, -0.25, 1.05), scale=1.0), props("pipe_lamp"), WARM, 6)
    kit.lamp((1.05, -0.2, 1.42), WARM, 7, 0.03)
    for k in range(20):
        t = k / 19
        x = -w / 2 - 0.1 + (w + 0.2) * t
        kit.placed((x, -0.46 + dice.uniform(-0.04, 0.04), dice.choice((0.72, 0.66, 0.45, 0.2))), dice.uniform(-40, 40), dice.uniform(10, 45), scale=dice.uniform(0.55, 0.95)).model(props(("fern", "fern", "calathea")[k % 3]))
    for k in range(11):
        p.creeper(kit.placed((0, -0.46, 0)), [(-w / 2 + (w * k) / 10, dice.uniform(0.86, 1.06))], dice, 0.52, k % 3 > 0)
    for s in (-1, 1):
        p.urn(kit.placed((s * 1.75, -0.35, 0)), props, "pachira" if s < 0 else "ficus", 1.0)
        kit.placed((s * 1.1, 0.0, 1.05), 180, scale=0.55).model(props("boombox"))


def cinema(kit, props):
    """The upper end of the stairs: a small cinema between books."""
    R = Rooms
    kit.heap.room = R.CINEMA
    dice = random.Random(71)
    x0, x1, y0, y1 = SIDE + 0.2, RIGHT - 0.3, DEEP + 0.2, BACK - 0.3
    p.balustrade(kit, (11.6, 34.0), (11.6, y0 + 0.02), UP, 1.02)
    p.newel(kit, 11.6, 34.05, UP)
    rise = (RIDGE_HIGH - EAVES) / (RIDGE_X - MID)
    for k in range(7):
        y = y0 + 1.1 + k * (y1 - y0 - 2.2) / 6
        kit.beam((x1, y, EAVES + 0.2 * rise - 0.10), (x0, y, RIDGE_HIGH - 0.12), 0.14, 0.20, "beam", bevel=0.012)
        kit.box((x0, y - 0.09, EAVES - 0.05), (x1, y + 0.09, EAVES + 0.17), "beam", bevel=0.012, fine=0.8, skip="we", spin=True)
    # The screen on the back wall, and its light.
    north = kit.placed((x0, y1, UP))
    cx = 3.15
    north.quad([(cx - 1.5, -0.05, 1.05), (cx + 1.5, -0.05, 1.05), (cx + 1.5, -0.05, 3.15), (cx - 1.5, -0.05, 3.15)], "screens", pictures=[(0, 0), (1, 0), (1, 1), (0, 1)], glow=2.2, fine=0.0)
    poster_frame(north.placed((cx, 0, 2.1)), 3.0, 2.1, "black", 0.07, 0.10)
    north.lamp((cx, -0.12, 2.1), (1.0, 0.92, 0.74), 60, 0.1, size=(2.8, 1.9), aim=(0, -1, 0))
    for s in (-1, 1):
        p.curtain(north.placed((cx + s * 2.0 - 0.45, -0.06, 0.05)), 0.9, 3.6, folds=5, seed=4 + s)
    north.box((0.2, -0.30, 3.62), (x1 - x0 - 0.2, 0, 3.74), "beam", bevel=0.01, fine=0.8)
    # Seats in three rows, none like the other.
    for x, y, a, name, tint in ((9.0, 38.9, 180, "grand_sofa", (0.9, 0.5, 0.45)), (11.6, 39.0, 170, "green_chair", (1, 1, 1)), (8.6, 36.9, 184, "red_sofa", (1, 1, 1)), (10.7, 36.9, 178, "modern_chair", (0.7, 0.6, 0.5)), (12.2, 37.1, 172, "arm_chair", (0.8, 0.5, 0.45))):
        seat(kit.placed((0, 0, UP)), props, name, x, y, a + 0, tint)
    p.rug(kit, 9.6, 39.6, UP, 2.6, 4.2, 0, 90)
    stand = kit.placed((10.05, 35.1, UP))
    for k in range(3):
        a = TAU * k / 3 + 0.5
        stand.rod((0.32 * math.cos(a), 0.32 * math.sin(a), 0), (0.03 * math.cos(a), 0.03 * math.sin(a), 1.15), 0.014, "wood", sides=6)
    stand.lathe([(0.0, 1.15), (0.14, 1.15), (0.14, 1.17), (0.0, 1.17)], "beam", sides=10)
    stand.placed((0, 0, 1.17), 180, scale=1.35).model(props("projector"))
    stand.solid((-0.25, -0.25, 0), (0.25, 0.25, 1.2), None, soft=True)
    kit.heap.beams.append(dict(at=(10.05, 35.45, UP + 1.45), to=(x0 + cx, y1, UP + 2.1), wide=3.0, high=2.1))
    # Books and sets along the left wall.
    west = kit.placed((x0, y0, UP), 90)
    for k in range(4):
        a = 3.1 + k * 1.42
        west.placed((a + 0.7, -0.30, 0)).model(props("bookshelf"), tint=(0.8, 0.65, 0.55))
        for row in range(4):
            z = 0.22 + row * 0.47
            west.box((a + 0.08, -0.46, z), (a + 1.32, -0.12, z + 0.31), "books", skip="dn", shift=vec(0.31 * row + 0.2 * k, 0.0, 0.25 * ((row + k) % 4) - z + 0.0), fine=0.5)
        west.solid((a, -0.6, 0), (a + 1.4, 0, 2.06), None, soft=True)
        west.lamp((a + 0.7, -0.75, 2.45), WARM, 18, 0.05, aim=(0, 0.35, -1), cone=120)
        west.placed((a + 0.7, -0.3, 2.06), dice.uniform(-10, 10)).model(props(("television", "suitcase", "boombox", "small_television")[k]))
    p.sign(kit.placed((9.5, y0, UP + 2.8), 180), "cinema", 1.1, 0.55)
    kit.lamp((9.5, y0 + 0.4, UP + 3.3), WARM, 14, 0.04, aim=(0, -0.4, -1), cone=100)
    p.hang(kit, props("fan"), (9.6, 31.0, EAVES - 0.05), 0.3, 1.1, power=0)
    p.hang(kit, props("glass_chandelier"), (9.4, 29.6, EAVES - 0.05), 0.5, 1.4, power=100, glow=5)
    p.hang(kit, props("chinese_lamp"), (9.4, 33.6, EAVES - 0.05), 0.4, 1.1, power=60, glow=4)
    east = kit.placed((x1, y1, UP), -90)
    for k in range(4):
        own = east.placed((1.2 + k * 1.75, 0, 1.75))
        p.picture(own, None, (0.8, 1.2), p.poster_uv((k * 2 + 3) % 8))
        poster_frame(own, 0.8, 1.2)
        p.shining(own.placed((0, 0, 0.85)), props("sconce"), AMBER, 7)
        own.lamp((0, -0.24, 0.92), AMBER, 14, 0.05)


def velvet_bar(kit, props):
    """Red velvet on every wall, and a counter like black glass."""
    R = Rooms
    kit.heap.room = R.VELVET
    dice = random.Random(81)
    x0, x1, y0, y1 = MID + 0.2, RIGHT - 0.3, FRONT + 0.3, DEEP - 0.2
    rise = (RIDGE_HIGH - EAVES) / (RIDGE_X - MID)
    # Rafters with red and amber bulbs along them.
    for k in range(6):
        y = y0 + 0.7 + k * (y1 - y0 - 1.4) / 5
        for s in (-1, 1):
            foot = x0 if s < 0 else x1
            a, b = vec(foot, y, EAVES + 0.2 * rise - 0.10), vec(RIDGE_X, y, RIDGE_HIGH - 0.12)
            kit.beam(a, b, 0.14, 0.20, "beam", bevel=0.012)
            for j in range(7):
                at = a + (b - a) * (j + 0.5) / 7 - (0, 0, 0.20)
                colour = RED if (j + k) % 2 else AMBER
                p.bulb(kit, at, colour, 0.055, 3.2, sides=8)
                if j % 2:
                    kit.lamp(at - (0, 0, 0.08), colour, 20, 0.07)
        kit.box((x0, y - 0.09, EAVES - 0.05), (x1, y + 0.09, EAVES + 0.17), "beam", bevel=0.012, fine=0.8, skip="we", spin=True)
    # The bar in the middle of the inner wall.
    bar = kit.placed((1.6, 23.3, UP))
    p.counter(bar, 6.2, 0.66, 1.12, "tin_red", "black", lit=RED, power=36)
    bar.quad([(0, -0.13, 1.1215), (6.2, -0.13, 1.1215), (6.2, 0.65, 1.1215), (0, 0.65, 1.1215)], "mirror_black", fine=0.4)
    north = kit.placed((1.4, y1, UP))
    north.box((0, -0.55, 0), (6.6, 0, 0.95), "panel", fine=0.6, skip="dn", tint=(0.6, 0.3, 0.26))
    north.solid((0, -0.55, 0), (6.6, 0, 3.0), None)
    kit.person((4.6, 24.62, UP), "serve", 180, 1.9)
    for x, y, a in ((8.6, 21.3, 110), (7.8, 21.6, -75), (1.0, 19.6, -120), (1.7, 19.0, 45)):
        kit.person((x, y, UP), "talk", a)
    for k in range(6):
        for row in range(3):
            if k in (2, 3) and row < 2:
                continue
            p.shelf_box(north, 0.03 + k * 1.09, 1.15 + row * 0.60, 1.09 + k * 1.09, 1.73 + row * 0.60, dice, light=RED if (k + row) % 2 else AMBER, power=7)
    glassy(north.placed((3.3, -0.03, 1.74)), 2.0, 1.05)
    poster_frame(north.placed((3.3, 0, 1.74)), 2.0, 1.05, "gold", 0.07, 0.07)
    for k in range(6):
        x = 0.55 + k * 1.02
        bar.placed((x, -0.55, 0), dice.uniform(0, 360)).model(props("bar_stool"), tint=(1.0, 0.45, 0.4))
        bar.solid((x - 0.2, -0.75, 0), (x + 0.2, -0.35, 0.78), None, soft=True)
        bar.person((x, -0.58, props("bar_stool").size[2]), "stool", 0)
        p.glass(bar.placed((x + 0.3, 0.12, 1.122)), dice)
    for k in range(3):
        fringed(kit, (2.6 + 2.1 * k, 23.55, UP + 2.9), dice)
    # Curtains around the room, with gaps for the windows, doors and pictures.
    south = kit.placed((x1, y0, UP), 180)
    high = EAVES - UP - 0.1
    for a, b, tie in ((0.05, 0.8, 0), (2.4, 5.5, 0), (7.3, 10.6, 0), (12.2, 13.25, 0)):
        p.curtain(south.placed((a, -0.02, 0.02)), b - a, high, folds=max(3, round((b - a) * 3.2)), seed=int(a * 10))
    for x, wide in ((1.6, 1.4), (6.4, 1.6), (11.4, 1.4)):
        for s in (-1, 1):
            p.curtain(south.placed((x + (0 if s > 0 else -wide / 2 - 0.1), -0.03, 0.02)), wide / 2 + 0.1, high, folds=4, tie=s * 0.95, seed=int(x * 7) + s)
    east = kit.placed((x1, y1, UP), -90)
    for a, b in ((0.05, 2.6), (4.4, 6.9), (8.7, 10.65)):
        p.curtain(east.placed((a, -0.02, 0.02)), b - a, high, folds=max(3, round((b - a) * 3.2)), seed=int(a * 13) + 3)
    for x in (3.5, 7.8):
        east.box((x - 0.8, -0.03, 0), (x + 0.8, 0, high), "tin_red", fine=0.5, skip="n")
        own = east.placed((x, -0.03, 1.75), scale=1.7)
        p.picture(own, props("rich_frame"), (0.40, 0.50), p.cover_uv(3 if x < 5 else 0))
        for s in (-1, 1):
            p.shining(east.placed((x + s * 0.66, -0.03, 1.8)), props("sconce"), AMBER, 8)
            east.lamp((x + s * 0.66, -0.27, 1.9), AMBER, 20, 0.05)
    west = kit.placed((x0, y0, UP), 90)
    for a, b in ((0.05, 3.95), (6.05, 10.65)):
        p.curtain(west.placed((a, -0.02, 0.02)), b - a, high, folds=round((b - a) * 3.0), seed=int(a * 17) + 5)
    # Sofas and low tables.
    here = kit.placed((0, 0, UP))
    for x, y, a, name, tint in ((3.2, 17.3, 90, "grand_sofa", (1.0, 0.42, 0.38)), (5.9, 17.3, -90, "red_sofa", (1, 1, 1)), (9.6, 16.4, 180, "grand_sofa", (1.0, 0.42, 0.38)), (8.0, 18.4, 60, "arm_chair", (0.9, 0.4, 0.35)), (11.6, 18.3, -60, "arm_chair", (0.9, 0.4, 0.35)),
                                (12.3, 22.6, -90, "grand_sofa", (1.0, 0.42, 0.38)), (10.2, 21.9, 80, "ottoman", (0.8, 0.4, 0.4)), (10.2, 23.4, 95, "ottoman", (0.8, 0.4, 0.4))):
        seat(here, props, name, x, y, a, tint)
    for x, y in ((4.55, 17.3), (9.8, 18.0), (11.15, 22.6)):
        here.placed((x, y, 0), 45, scale=0.72).model(props("coffee_table"), tint=(0.8, 0.6, 0.5))
        here.solid((x - 0.4, y - 0.4, 0), (x + 0.4, y + 0.4, 0.42), None, soft=True)
        p.shining(here.placed((x, y, 0.41)), props("candles"), CANDLE, 6)
        here.lamp((x, y, 0.88), CANDLE, 12, 0.04)
        for k in range(3):
            p.glass(here.placed((x + dice.uniform(-0.3, 0.3), y + dice.uniform(-0.3, 0.3), 0.41)), dice)
    p.rug(kit, 4.55, 17.3, UP, 2.4, 3.6, 0, 0, tint=(1.0, 0.7, 0.7))
    p.rug(kit, 9.8, 17.9, UP, 2.4, 3.6, 0, 90, tint=(1.0, 0.7, 0.7))
    p.hang(kit, props("chandelier"), (6.75, 19.8, EAVES - 0.05), 0.5, 1.9, power=130, glow=4, colour=AMBER)


def fringed(kit, at, dice):
    """A lamp with rings of glass beads that hang in a fringe."""
    own = kit.placed(at)
    for r, z in ((0.34, 0.0), (0.25, 0.10), (0.15, 0.19)):
        own.lathe([(r, z), (r + 0.012, z), (r + 0.012, z + 0.02), (r, z + 0.02)], "gold", sides=18)
        n = int(r * 90)
        for k in range(n):
            a = TAU * k / n
            x, y = r * math.cos(a), r * math.sin(a)
            long = 0.24 if r > 0.3 else 0.18
            own.quad([(x - 0.006 * math.sin(a) * -1, y - 0.006 * math.cos(a), z - long), (x + 0.006 * math.sin(a) * -1, y + 0.006 * math.cos(a), z - long), (x + 0.006 * math.sin(a) * -1, y + 0.006 * math.cos(a), z), (x - 0.006 * math.sin(a) * -1, y - 0.006 * math.cos(a), z)], "glow", tint=np.array(AMBER) * 1.6)
            own.quad([(x - 0.006 * math.sin(a) * -1, y - 0.006 * math.cos(a), z), (x + 0.006 * math.sin(a) * -1, y + 0.006 * math.cos(a), z), (x + 0.006 * math.sin(a) * -1, y + 0.006 * math.cos(a), z - long), (x - 0.006 * math.sin(a) * -1, y - 0.006 * math.cos(a), z - long)], "glow", tint=np.array(AMBER) * 1.6)
    own.rod((0, 0, 0.1), (0, 0, 1.2), 0.008, "gold", sides=5)
    kit.lamp((at[0], at[1], at[2] - 0.12), AMBER, 60, 0.15)


def roof_terrace(kit, props):
    """Planks under the open sky, a white statue on a little castle, and a clock."""
    R = Rooms
    kit.heap.room = R.ROOF
    dice = random.Random(91)
    x0, x1, y0, y1 = LEFT, MID - 0.2, FRONT, DEEP - 0.2
    p.floor(kit, x0 + 0.3, y0 + 0.3, x1, y1, UP, "deck", finer=1.2, thick=SLAB, colour=(0.3, 0.25, 0.2))
    kit.solid((x0, y0, UNDER), (x1, y1, UP), (0.3, 0.25, 0.2))
    # A low wall around it with iron railings.
    p.wall(kit, (x0, y0 + 0.15), (x1, y0 + 0.15), UP, UP + 0.45, "brick_plaster", "stone", (), 0.3, (R.GARDEN, R.ROOF), colour=BRICK)
    p.wall(kit, (x0 + 0.15, y1 + 0.2), (x0 + 0.15, y0), UP, UP + 0.45, "mossy_plaster", "stone", (), 0.3, (R.SHELL, R.ROOF), colour=PLASTER)
    kit.heap.room = R.ROOF
    kit.box((x0 - 0.04, y0 - 0.04, UP + 0.45), (x1, y0 + 0.34, UP + 0.53), "stone", bevel=0.02, fine=1.0, skip="d")
    kit.box((x0 - 0.04, y0 + 0.34, UP + 0.45), (x0 + 0.34, y1, UP + 0.53), "stone", bevel=0.02, fine=1.0, skip="d")
    railing(kit, (x0 + 0.15, y0 + 0.15), (x1, y0 + 0.15), UP + 0.53)
    railing(kit, (x0 + 0.15, y1), (x0 + 0.15, y0 + 0.15), UP + 0.53)
    castle(kit.placed((-10.4, 24.2, UP)), props)
    for x, y, a in ((-6.4, 21.6, 150), (-6.9, 20.9, -35), (-2.0, 18.0, 60), (-9.9, 17.9, 170), (-3.4, 22.6, 100), (-4.2, 22.4, -80)):
        kit.person((x, y, UP), "talk", a)
    clock_tower(kit.placed((-2.15, 24.6, UP)), props)
    # Benches along the railings and tables between them.
    for x in (-11.2, -8.3, -4.9, -2.4):
        own = kit.placed((x, y0 + 0.75, UP), 180)
        long_bench(own, 2.3)
        for s in (-0.5, 0.45):
            own.person((s, -0.17, 0.465), "sit", 180, 0.5)
        table(kit, props, x, y0 + 1.75, UP, 0, "cafe_table", "wood_chair", (180,), 0.62, 0.3)
        p.shining(kit.placed((x + 0.1, y0 + 1.75, UP + 0.75)), props("brass_lantern"), CANDLE, 5)
        kit.lamp((x + 0.1, y0 + 1.75, UP + 0.98), CANDLE, 9, 0.04)
    for y in (18.7, 21.4):
        own = kit.placed((x0 + 0.75, y, UP), 90)
        long_bench(own, 2.2)
    for x, y, a in ((-7.6, 19.2, 20), (-4.0, 19.6, 70), (-9.9, 20.4, -15)):
        table(kit, props, x, y, UP, a, "round_table", "wood_chair", (0, 120, 240), 0.85, 0.45)
        p.shining(kit.placed((x, y, UP + 0.785)), props("oil_lamp"), CANDLE, 6)
        kit.lamp((x, y, UP + 1.25), CANDLE, 14, 0.04)
    for x, y in ((-12.6, 16.0), (-0.95, 16.2), (-12.7, 22.2), (-6.0, 25.2)):
        lamp_post(kit, props, x, y, UP, 70, 0.92)
    posts = ((-12.6, 16.0, UP + 3.45), (-0.95, 16.2, UP + 3.45), (-12.7, 22.2, UP + 3.45), (-6.0, 25.2, UP + 3.45), (MID - 0.2, 21.8, UP + 3.4), (-6.6, 16.0, UP + 3.6))
    for a, b in ((0, 1), (0, 3), (1, 3), (2, 4), (2, 1), (0, 4)):
        p.string(kit, posts[a], posts[b], 0.45, 0.6)
    for x, y, name, size in ((-13.0, 17.4, "ficus", 1.4), (-0.95, 18.3, "pachira", 1.2), (-5.4, 25.4, "bush", 1.3), (-8.8, 25.5, "bush", 1.2), (-13.0, 20.0, "calathea", 1.7), (-0.9, 22.6, "ficus", 1.3)):
        p.urn(kit.placed((x, y, UP)), props, name, size)
    # Doors to the gallery and to the velvet bar.
    for x, wide in ((-7.0, 0.9),):
        for s in (-1, 1):
            p.french_door(kit.placed((x + s * wide, DEEP - 0.14, UP + 0.02)), wide, 2.46, -84, hand=-s, material="red_planks")
    for s in (-1, 1):
        p.french_door(kit.placed((MID - 0.14, 20.3 - s * 0.9, UP + 0.02), -90), 0.9, 2.46, -84, hand=-s, material="red_planks")
    for x, y, a in ((-8.3, DEEP - 0.2, 0), (-5.7, DEEP - 0.2, 0), (MID - 0.2, 18.9, -90), (MID - 0.2, 21.7, -90)):
        p.shining(kit.placed((x, y, UP + 2.3), a, scale=1.2), props("sconce"), WARM, 8)
        way = (0, -0.26) if a == 0 else (-0.26, 0)
        kit.lamp((x + way[0], y + way[1], UP + 2.35), WARM, 26, 0.06)
    # On the shingles: bicycles, bulbs, letters.
    rise = (HALL_HIGH - EAVES) / (RIDGE_Y - DEEP)
    tilt = math.degrees(math.atan(rise))
    for x, up, turn_, tint in ((-11.6, 2.2, 8, (0.35, 0.05, 0.04)), (-8.2, 4.1, -12, (0.05, 0.18, 0.24)), (-4.4, 2.6, 14, (0.40, 0.26, 0.04)), (-1.9, 4.6, -6, (0.06, 0.20, 0.10))):
        own = kit.placed((x, DEEP + up, EAVES + up * rise + 0.16), 0, tilt)
        p.bicycle(own.placed((0, 0, 0.0), turn_, -90 + 6).placed((-0.5, 0, 0)), tint, True)
        kit.lamp((x + 0.3, DEEP + up - 0.6, EAVES + up * rise + 0.6), WARM, 30, 0.1)
    for up in (1.2, 3.4, 5.6):
        a = (LEFT + 0.3, DEEP + up, EAVES + up * rise + 0.45)
        b = (MID - 0.4, DEEP + up, EAVES + up * rise + 0.45)
        p.string(kit, a, b, 0.15, 0.7, power=4)
    gable_sign = kit.placed((RIDGE_X, FRONT - 0.03, EAVES + 0.62))
    p.sign(gable_sign, "station", 5.4, 0.84)
    for x in (-1.8, 0.0, 1.8):
        p.shining(gable_sign.placed((x, 0, 1.05 - abs(x) * 0.18), scale=0.62), props("gooseneck"), WARM, 7)
        gable_sign.lamp((x, -0.62, 0.85), WARM, 40, 0.08, aim=(0, 0.6, -0.5), cone=120)


def railing(kit, a, b, z, high=0.62):
    """Wrought iron with rings between two bars."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    long = np.linalg.norm(b - a)
    own = kit.placed((a[0], a[1], z), math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])))
    for h in (0.05, 0.40, high):
        own.box((0, -0.012, h - 0.012), (long, 0.012, h + 0.012), "black_iron", fine=1.2)
    count = round(long / 0.16)
    for k in range(count + 1):
        x = k * long / count
        own.box((x - 0.007, -0.007, 0), (x + 0.007, 0.007, high), "black_iron", skip="du")
        if k < count:
            m = x + 0.5 * long / count
            r = 0.062
            own.tube([(m + r * math.cos(t), 0, 0.51 + r * math.sin(t)) for t in np.linspace(0, TAU, 9)[:-1]], 0.006, "black_iron", sides=3, closed=True)
    own.solid((0, -0.04, 0), (long, 0.04, high + 0.02), (0.03, 0.03, 0.03), look="rail")


def long_bench(kit, long):
    """Boards on iron feet, with a back. Its front looks to -y."""
    for y in (-0.36, -0.22, -0.08):
        kit.box((-long / 2, y - 0.06, 0.43), (long / 2, y + 0.06, 0.465), "timber", bevel=0.006, fine=0.7, spin=False)
    for z in (0.62, 0.78, 0.94):
        kit.placed((0, 0.06 + (z - 0.6) * 0.18, z), 0, -10).box((-long / 2, -0.015, -0.06), (long / 2, 0.015, 0.06), "timber", bevel=0.006, fine=0.7)
    for x in (-long / 2 + 0.2, long / 2 - 0.2):
        kit.box((x - 0.02, -0.40, 0), (x + 0.02, -0.36, 0.43), "black_iron")
        kit.box((x - 0.02, 0.0, 0), (x + 0.02, 0.04, 0.43), "black_iron")
        kit.box((x - 0.02, -0.40, 0.40), (x + 0.02, 0.04, 0.43), "black_iron")
        kit.beam((x, 0.03, 0.42), (x, 0.13, 1.0), 0.04, 0.02, "black_iron")
    kit.solid((-long / 2, -0.42, 0), (long / 2, 0.02, 0.46), None, soft=True)
    kit.solid((-long / 2, 0.02, 0), (long / 2, 0.14, 1.0), None, soft=True)


def castle(kit, props):
    """A little gatehouse with arches of green tiles. On it stands a white figure with open
    arms, lit from below."""
    w, d, h = 1.55, 1.15, 2.55
    ring = [((-w, -d), (w, -d)), ((w, -d), (w, d)), ((w, d), (-w, d)), ((-w, d), (-w, -d))]
    for (a, b) in ring:
        # The walls meet at their outer sides.
        a, b = np.array(a), np.array(b)
        a, b = a - 0.15 * (b - a) / np.linalg.norm(b - a), b + 0.15 * (b - a) / np.linalg.norm(b - a)
        long = math.hypot(b[0] - a[0], b[1] - a[1])
        half = 0.62 if long > 3.0 else 0.45
        p.wall(kit, a, b, 0, h, "worn", "worn", [arch(long / 2 - half, long / 2 + half, 1.45, 1.45 + half)], 0.3, (Rooms.ROOF, Rooms.ROOF), "lattice", colour=(0.5, 0.46, 0.38))
        own = kit.placed((*a, 0), math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])))
        n = 12
        for k in range(n):
            t0, t1 = math.pi * k / n, math.pi * (k + 1) / n
            ri, ro = half, half + 0.16
            m = long / 2
            q = [(m - ri * math.cos(t0), -0.165, 1.45 + ri * math.sin(t0)), (m - ri * math.cos(t1), -0.165, 1.45 + ri * math.sin(t1)), (m - ro * math.cos(t1), -0.165, 1.45 + ro * math.sin(t1)), (m - ro * math.cos(t0), -0.165, 1.45 + ro * math.sin(t0))]
            own.quad(q, "green_tiles")
            # The field above the arch is tiled up to a border.
            top = 1.45 + half + 0.42
            q = [(m - ro * math.cos(t0), -0.158, 1.45 + ro * math.sin(t0)), (m - ro * math.cos(t1), -0.158, 1.45 + ro * math.sin(t1)), (m - ro * math.cos(t1), -0.158, top), (m - ro * math.cos(t0), -0.158, top)]
            own.quad(q, "lattice")
        for x in (long / 2 - half - 0.17, long / 2 + half + 0.10):
            own.box((x, -0.185, 0), (x + 0.07, -0.15, top + 0.05), "green_tiles", skip="nd")
        own.box((long / 2 - half - 0.17, -0.185, top), (long / 2 + half + 0.17, -0.15, top + 0.06), "green_tiles", skip="n")
    kit.box((-w - 0.22, -d - 0.22, h), (w + 0.22, d + 0.22, h + 0.14), "stone", bevel=0.03, fine=0.8)
    kit.solid((-w - 0.2, -d - 0.2, h), (w + 0.2, d + 0.2, h + 0.12), (0.5, 0.46, 0.38))
    kit.solid((-w - 0.2, -d - 0.2, h + 0.12), (w + 0.2, d + 0.2, h + 0.5), None)
    # Battlements.
    for (a, b) in ring:
        a, b = np.array(a) * 1.08, np.array(b) * 1.08
        for k in range(5):
            at = a + (b - a) * (k + 0.0) / 5
            kit.box((at[0] - 0.16, at[1] - 0.16, h + 0.14), (at[0] + 0.16, at[1] + 0.16, h + 0.52), "worn", bevel=0.015, skip="d", fine=0.5)
    kit.lathe([(0.0, h + 0.14), (0.62, h + 0.14), (0.62, h + 0.34), (0.48, h + 0.40), (0.48, h + 0.62), (0.56, h + 0.68), (0.0, h + 0.68)], "stone", sides=16)
    figure(kit.placed((0, 0, h + 0.68)))
    dice = random.Random(29)
    for a, x, z in ((0, -1.45, 2.5), (0, -1.15, 2.62), (0, 1.35, 2.6), (90, -1.0, 2.6), (90, -0.4, 2.62), (90, 0.7, 2.6), (-90, 0.8, 2.6), (-90, 0.2, 2.62)):
        p.creeper(kit.placed((0, 0, 0), a).placed((0, -(d if a == 0 else w) - 0.17, 0)), [(x, z), (x + 0.2, z - 0.35)], dice, 0.8, True)
    # Floodlights behind the battlements, so that one sees their backs from the terrace.
    for x, y in ((-1.0, -0.85), (1.0, -0.85), (0.0, 0.85)):
        p.floodlight(kit, (x, y, h + 0.32), (0.0, 0.0, h + 1.9), COOL, 90, stand=0.18)
    kit.lamp((0, 0, 1.9), (0.2, 1.0, 0.55), 30, 0.08)


def figure(kit):
    """Somebody in a long robe with open arms, two metres and a half high."""
    folds = 9

    def robe(s, t):
        a = s * TAU
        r = np.interp(t, [0, 0.10, 0.45, 0.62, 0.76, 0.84, 0.88, 0.90], [0.34, 0.31, 0.22, 0.19, 0.225, 0.19, 0.09, 0.065])
        wave = 1 + (0.11 * (1 - t) ** 0.7 * np.sin(a * folds) + 0.04 * np.sin(a * folds * 2 + 5 * t)) * (t < 0.80)
        wide = np.interp(t, [0, 0.6, 0.78, 0.9], [1.0, 1.05, 1.35, 1.0])
        return r * wave * wide * np.cos(a), r * wave * np.sin(a) * 0.86, t * 2.5

    kit.surface(robe, 54, 26, "statue")
    kit.placed((0, 0, 2.38)).ball((0, 0, 0), 0.115, "statue", sides=14, rings=10, squash=1.22)
    # Hair, and a wreath of leaves.
    kit.placed((0, 0.035, 2.40)).ball((0, 0, 0), 0.128, "statue", sides=14, rings=8, squash=1.12)
    for k in range(13):
        a = TAU * k / 13
        kit.placed((0.125 * math.cos(a), 0.02 + 0.125 * math.sin(a), 2.47), math.degrees(a), 0, 24).lathe([(0.0, -0.06), (0.028, 0.0), (0.0, 0.10)], "statue", sides=5)
    for s in (-1, 1):
        shoulder, elbow, wrist, tip = vec(s * 0.21, 0.0, 2.02), vec(s * 0.62, -0.03, 1.98), vec(s * 1.02, -0.10, 2.05), vec(s * 1.22, -0.13, 2.09)
        kit.tube([shoulder, elbow, wrist, tip], [0.085, 0.062, 0.038, 0.018], "statue", sides=9, caps=True)

        def sleeve(u, v, s=s):
            along = u
            x = s * (0.18 + 0.72 * along)
            drop = v * (0.11 + 0.27 * np.sin(np.clip(along, 0, 1) * math.pi * 0.62 + 0.75) ** 1.4 + 0.05 * np.sin(along * 17 + s))
            y = -0.02 + (0.045 * np.sin(along * 26) + 0.02 * np.sin(along * 11)) * v
            return x, y, 2.07 - drop

        kit.surface(sleeve, 24, 8, "statue", both=True)
        kit.surface(lambda u, v, f=sleeve: tuple(np.asarray(q) + (0.0, 0.05, 0.0)[k] for k, q in enumerate(f(u, v))), 24, 8, "statue", both=True)


def clock_tower(kit, props):
    """The clock of a small station, slim and square."""
    w, h = 0.78, 4.6
    kit.box((-w, -w, 0), (w, w, 0.5), "stone", bevel=0.03, fine=0.7, skip="d")
    kit.box((-w + 0.08, -w + 0.08, 0.5), (w - 0.08, w - 0.08, h), "worn", bevel=0.02, fine=0.7, skip="du")
    for z in (1.6, 3.0):
        kit.box((-w + 0.02, -w + 0.02, z), (w - 0.02, w - 0.02, z + 0.10), "stone", bevel=0.02, fine=0.7)
    kit.box((-w - 0.04, -w - 0.04, h), (w + 0.04, w + 0.04, h + 0.12), "stone", bevel=0.02, fine=0.7)
    top = h + 1.5
    kit.box((-w + 0.02, -w + 0.02, h + 0.12), (w - 0.02, w - 0.02, top), "timber", bevel=0.02, fine=0.6, skip="du", tint=(0.8, 0.9, 0.85))
    u, v, du, dv = p.sign_uv("clock")
    for k in range(4):
        side = kit.placed((0, 0, h + 0.82), 90 * k)
        n = 20
        ring = [(0.56 * math.cos(TAU * j / n), -w + 0.0, 0.56 * math.sin(TAU * j / n)) for j in range(n)]
        side.fan(ring, (0, -1, 0), "signs", (1, 1, 1), 1.8, [(u + du * (0.5 + 0.5 * math.cos(TAU * j / n)), v + dv * (0.5 + 0.5 * math.sin(TAU * j / n))) for j in range(n)])
        side.placed((0, -w + 0.01, 0), 0, 90).lathe([(0.55, 0.0), (0.60, 0.0), (0.60, 0.05), (0.55, 0.05)], "black_iron", sides=20)
        side.lamp((0, -w - 0.3, 0), WARM, 10, 0.2)
        kit.placed((0, 0, 0), 90 * k).fan([(-w - 0.1, -w - 0.1, top), (w + 0.1, -w - 0.1, top), (0, 0, top + 1.0)], (0, -1, 0.8), "rust")
    kit.box((-w - 0.1, -w - 0.1, top - 0.08), (w + 0.1, w + 0.1, top), "beam", fine=0.7)
    kit.rod((0, 0, top + 0.9), (0, 0, top + 1.7), 0.018, "black_iron", sides=5)
    kit.ball((0, 0, top + 1.35), 0.06, "gold", sides=8)
    kit.solid((-w + 0.08, -w + 0.08, 0), (w - 0.08, w - 0.08, h), (0.5, 0.46, 0.38))
    kit.solid((-w + 0.04, -w + 0.04, h), (w - 0.04, w - 0.04, top), (0.5, 0.46, 0.38))
    kit.heap.solids.append(dict(kind="roof", places=[(-w, -w, top), (w, -w, top), (w, w, top), (-w, w, top)] + [(0, 0, top + 1.0)] * 4, colour=(0.25, 0.16, 0.11), look="tiles", soft=False,
                                at=kit.at.tolist(), turn=kit.rotation.tolist(), scale=kit.scale))
    p.shining(kit.placed((0, -w + 0.08, 2.35), scale=1.2), props("sconce"), WARM, 8)
    kit.lamp((0, -w - 0.2, 2.4), WARM, 24, 0.06)
