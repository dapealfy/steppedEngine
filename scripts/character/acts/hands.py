"""The shapes of hands: how far each finger bends at its three joints, in degrees, from the
index to the little one; how far they spread; and the thumb, how far it bends, comes round in
front of the palm and stands off from there, in radians. The crowd has only one joint for all
fingers and one for their tips, and takes the middle of it all."""

SHAPES = dict(
    # Hanging down with nothing in them: half closed, never flat.
    loose=dict(bend=((22, 34, 18), (30, 40, 20), (36, 44, 22), (40, 46, 22)), spread=-3, thumb=(0.21, 0.24, 0.28), across=0.0),
    # Showing something: open but not stretched.
    open=dict(bend=((10, 18, 10), (14, 22, 12), (18, 26, 14), (22, 30, 16)), spread=4, thumb=(0.05, 0.15, 0.2), across=0.1),
    # Asking for something: the palm wide, the fingers a little hollow.
    begs=dict(bend=((12, 20, 12), (16, 22, 12), (20, 24, 12), (24, 28, 14)), spread=5, thumb=(-0.05, 0.1, 0.15), across=0.0),
    flat=dict(bend=((6, 8, 5), (8, 8, 5), (8, 10, 5), (10, 12, 6)), spread=1, thumb=(0.05, 0.05, 0.1), across=0.1),
    # To strike with: closed tight, and the thumb lies outside, across the first two fingers.
    fist=dict(bend=((80, 108, 70), (84, 108, 68), (87, 106, 66), (88, 103, 62)), spread=-3, thumb=(-0.46, 1.43, 0.87), across=0.05, lift=0.64),
    # Holding a fistful of somebody's shirt: there is cloth between the fingers and the palm, and
    # the thumb holds it against the side of the index.
    grasp=dict(bend=((64, 96, 48), (70, 96, 48), (74, 94, 48), (76, 90, 46)), spread=-2, thumb=(-0.13, 0.80, 1.10), across=0.54, lift=0.50),
    # Around a phone that lies along the fingers, with the thumb free above its glass.
    phone=dict(bend=((12, 46, 34), (14, 50, 36), (16, 52, 38), (20, 56, 40)), spread=2, thumb=(0.20, 0.25, 0.25), across=0.55),
    # The same at the ear: the index lies along its back.
    call=dict(bend=((20, 30, 18), (34, 46, 26), (40, 52, 28), (46, 56, 30)), spread=2, thumb=(0.25, 0.25, 0.25), across=0.55),
    # Around a pen that leans against the root of the index.
    pen=dict(bend=((4, 46, 42), (12, 52, 42), (34, 60, 36), (44, 60, 36)), spread=-2, thumb=(0.30, 0.28, 0.30), across=0.80),
    # Something small between thumb and fingers.
    pinch=dict(bend=((44, 42, 18), (50, 48, 22), (58, 56, 28), (62, 58, 30)), spread=-2, thumb=(0.35, 0.25, 0.25), across=0.8),
    # A cigarette between index and middle.
    smokes=dict(bend=((20, 22, 12), (24, 26, 14), (36, 44, 24), (42, 50, 28)), spread=1, thumb=(0.20, 0.25, 0.25), across=0.35),
    hook=dict(bend=((62, 68, 32), (64, 72, 34), (66, 74, 36), (68, 74, 36)), spread=0, thumb=(0.2, 0.3, 0.4), across=0.3),
    # Lying on a knee or somebody's back.
    rests=dict(bend=((22, 24, 12), (24, 26, 14), (26, 28, 14), (28, 30, 16)), spread=6, thumb=(0.0, 0.15, 0.2), across=0.1),
    thumb=dict(bend=((74, 90, 52), (78, 94, 52), (80, 94, 52), (80, 90, 52)), spread=-3, thumb=(-0.45, -0.15, -0.1), across=-0.1),
    cup=dict(bend=((34, 38, 20), (38, 40, 22), (42, 44, 24), (48, 48, 26)), spread=-4, thumb=(0.25, 0.2, 0.25), across=0.5),
    # Around a glass that is hot, by the ends of the fingers: they bend at their roots, the thumb
    # is across from them, and the palm stays away. As with counting, these angles are far from
    # everything that hands pass through on their way from one shape to another.
    glass=dict(bend=((45, 21, 12), (50, 23, 12), (52, 22, 12), (54, 22, 12)), spread=-9, thumb=(-1.08, -0.06, 0.22), across=-0.88),
    # Counting: the index, then the middle finger with it, then the ring finger as well. The others
    # are bent at their roots more than in a fist, so that the two joints which the crowd has for
    # all fingers together tell these three from everything else that hands do.
    one=dict(bend=((0, 4, 3), (86, 72, 30), (88, 70, 28), (88, 66, 26)), spread=0, thumb=(0.05, 0.62, 0.62), across=0.55),
    two=dict(bend=((0, 4, 3), (3, 5, 3), (87, 74, 30), (86, 70, 28)), spread=5, thumb=(0.10, 0.70, 0.66), across=0.72),
    three=dict(bend=((0, 4, 3), (2, 4, 3), (6, 7, 4), (92, 66, 24)), spread=5, thumb=(0.16, 0.78, 0.70), across=0.92),
)


def hands(body, shape, side=None, share=1.0):
    """Gives both hands a shape, or one of them, as far as `share` says."""
    for it in ("Left", "Right") if side is None else (side,):
        body.grip(it, share, **SHAPES[shape])
    return body
