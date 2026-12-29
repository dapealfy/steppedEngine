"""Rafael's body as Meshy made it from the user's picture. It stands in a T-pose: here it gets the size and the
place of the player's skeleton and arms as long as its bones, and then it is brought into the pose in which
that skeleton rests, as if it had come that way. All later steps find it where Tripo's body was.

Meshy models the four fingers of a hand as one piece: apart.py parts them first.

Reads assets/downloads/meshy/rafael-body-8k.glb (the fine mesh), rafael-body-rigged.glb (a lighter copy of it
with Meshy's joints and weights), colour.npy and old.npz. Writes cut.npz, light_cut.npz, light.npz, hands.npz,
laid.npz, stand.npz and meshy.npz: the lighter copy at rest with Meshy's weights, and the marks of his face.

Then muscles.py makes him stronger, by as much as PLAYER_BULK says, and armpits.py brings his armpits down to where
they lie on a man with such muscles.

Nothing here is measured by hand on one model. Where a joint lies in a limb is taken from the old body, which
has the same skeleton: as far from the middle of the limb as there. Meshy's own joints only say where elbows,
wrists and knuckles are along the arms.
"""

import json
import os
import struct
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils.kdtree import KDTree

import show
from apart import parted
from armpits import lowered
from hairline import SHIFT
from muscles import Skin, ramp, stronger
from places import BULK, ROOT, WORK

t0 = time.time()
TALL = 1.78
MM = 0.001
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def read(path):
    """A model's file: its corners in Blender's axes (x to his left, -y ahead, z up), where they lie in its
    picture, its triangles, and its joints with what they hold if it has any."""
    data = open(path, 'rb').read()
    length = struct.unpack('<I', data[12:16])[0]
    about = json.loads(data[20:20 + length])
    rest = data[28 + length:]
    kinds = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}
    sizes = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4, 'MAT4': 16}

    def get(number):
        a = about['accessors'][number]
        view = about['bufferViews'][a['bufferView']]
        count = sizes[a['type']]
        begin = view.get('byteOffset', 0) + a.get('byteOffset', 0)
        return np.frombuffer(rest, kinds[a['componentType']], a['count'] * count, begin).reshape(a['count'], count)

    turned = lambda p: np.stack([p[:, 0], -p[:, 2], p[:, 1]], 1).astype('f8')
    part = about['meshes'][0]['primitives'][0]
    out = dict(p=turned(get(part['attributes']['POSITION'])), uv=get(part['attributes']['TEXCOORD_0']).astype('f8'))
    out['t'] = get(part['indices']).reshape(-1, 3).astype('i8')
    if about.get('skins'):
        skin = about['skins'][0]
        bind = get(skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1).astype('f8')
        out['joints'] = turned(np.array([np.linalg.inv(m)[:3, 3] for m in bind]))
        out['names'] = [about['nodes'][i]['name'].split(':')[-1] for i in skin['joints']]
        out['held'] = (get(part['attributes']['JOINTS_0']).astype('i8'), get(part['attributes']['WEIGHTS_0']).astype('f8'))
    return out


def tree_of(points):
    tree = KDTree(len(points))
    for i, p in enumerate(points.tolist()):
        tree.insert(p, i)
    tree.balance()
    return tree


def middle(P, axis, where, only, slab=0.004):
    """The middle of what a plane across an axis cuts out of a body: halfway between its outermost corners."""
    piece = P[only & (np.abs(P[:, axis] - where) < slab)]
    out = (piece.min(0) + piece.max(0)) / 2
    out[axis] = where
    return out


K = np.load(WORK + '/old.npz')
names = [str(x) for x in K['names']]
ix = {n: i for i, n in enumerate(names)}
par = K['parents']
J = K['heads'].astype('f8')
B = len(names)
old = K['body_v'].astype('f8')
bone = lambda a, b: np.linalg.norm(J[ix[b]] - J[ix[a]])
side_of = lambda s: 'Left' if s > 0 else 'Right'

fine = read(ROOT + '/assets/downloads/meshy/rafael-body-8k.glb')
light = read(ROOT + '/assets/downloads/meshy/rafael-body-rigged.glb')
if sorted(light['names']) != sorted(names):
    raise SystemExit('Meshy\'s joints are not those of the player\'s skeleton')
# Both stand on the ground, around the same middle, and are as tall as he is.
scale = TALL / np.ptp(fine['p'][:, 2])
for it in (fine, light):
    low, high = it['p'].min(0), it['p'].max(0)
    to = -np.array([(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, low[2]])
    it['p'] = (it['p'] + to) * scale
    if 'joints' in it:
        it['joints'] = (it['joints'] + to) * scale

# Corners at the same place are one. Each triangle keeps its own places in the picture, whose first row is
# the lowest one here.
_, first, same = np.unique(np.round(fine['p'] * 2e6).astype('i8'), axis=0, return_index=True, return_inverse=True)
V = fine['p'][first]
T = same.ravel()[fine['t']]
uv = np.stack([fine['uv'][:, 0], 1 - fine['uv'][:, 1]], 1)[fine['t']]
whole = (T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 2] != T[:, 0])
T, uv = T[whole], uv[whole]
picture = np.load(WORK + '/colour.npy', mmap_mode='r')
high, wide = picture.shape[:2]
seen = np.asarray(
    picture[np.clip((uv[..., 1] * high).astype('i8'), 0, high - 1).ravel(), np.clip((uv[..., 0] * wide).astype('i8'), 0, wide - 1).ravel()], 'f8'
)
C = np.stack([np.bincount(T.ravel(), seen[:, i], len(V)) for i in range(3)], 1) / np.maximum(np.bincount(T.ravel(), minlength=len(V)), 1)[:, None]
print('his body:', len(V), 'corners,', len(T), 'triangles; made', round(scale, 4), 'times as large', f'{time.time() - t0:.0f}s')

# Meshy's joints and weights, in the order of the player's bones.
order = [light['names'].index(n) for n in names]
M = light['joints'][order]
R = light['p']
held = np.zeros((len(R), B))
for column in range(4):
    np.add.at(held, (np.arange(len(R)), np.argsort(order)[light['held'][0][:, column]]), light['held'][1][:, column])
held /= np.maximum(held.sum(1, keepdims=True), 1e-9)

# Meshy models the four fingers of a hand as one piece with grooves between them. Here they are parted.
four = ('Index', 'Middle', 'Ring', 'Pinky')
for s in (1, -1):
    side = 'Left' if s > 0 else 'Right'
    mirrored = V * [s, 1, 1]
    fingers = [[M[ix[f'{side}Hand{f}{k}']] * [s, 1, 1] for k in (1, 2, 3)] for f in four]
    mirrored, T, uv, C = parted(mirrored, T, uv, C, mirrored[:, 0] > M[ix[side + 'Hand']][0] * s, fingers, s < 0)
    V = mirrored * [s, 1, 1]
E = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)

# The marks of his face. He is far darker where he has hair than where he has none.
bright = C @ np.array([0.3, 0.59, 0.11])
chest = (np.abs(V[:, 0]) < 0.15) & (V[:, 2] > 1.1) & (V[:, 2] < 1.4)
dark = bright < 0.6 * np.median(bright[chest])
crown = V[:, 2].max()
head = V[:, 2] > crown - 0.26
face = head & ~dark & (np.abs(V[:, 0]) < 0.02) & (V[:, 2] < crown - 0.10)
nose = V[np.argmin(np.where(face, V[:, 1], 9))]


def eye(s):
    """Where an eye looks out: the dark of its iris. Going up from the nose there are three dark bands beside
    it: the eye, the brow and the hair. Returns the eye and how high the brow is."""
    column = (V[:, 0] * s > 0.012) & (V[:, 0] * s < 0.055) & (V[:, 1] < nose[1] + 0.05)
    heights = np.arange(nose[2] + 0.012, nose[2] + 0.076, 0.002)
    shade = np.array([dark[column & (np.abs(V[:, 2] - z) < 0.001)].mean() for z in heights])
    brow = np.nonzero((heights > nose[2] + 0.035) & (shade > 0.4))[0]
    window = column & (V[:, 2] > nose[2] + 0.012) & (V[:, 2] < heights[brow[0]] - 0.004)
    iris = window & (bright < np.percentile(bright[window], 10))
    at = np.median(V[iris], 0)
    for _ in range(4):
        at = V[iris & (np.linalg.norm(V - at, axis=1) < 0.0065)].mean(0)
    above = brow[np.cumsum(np.diff(brow, prepend=brow[0]) > 1) == 0]
    return (at, heights[above].mean())


eyes, brows = (lambda both: (np.array([both[0][0], both[1][0]]), (both[0][1] + both[1][1]) / 2))([eye(1), eye(-1)])
apart = eyes[0, 0] - eyes[1, 0]
# His lips meet in the notch of the line down the middle of his face, about as far below his eyes as these are apart.
steps = np.arange(eyes[:, 2].mean() - 1.25 * apart, eyes[:, 2].mean() - 0.8 * apart, 0.0005)
line = head & (np.abs(V[:, 0]) < 0.004) & (V[:, 1] < nose[1] + 0.05)
shape = np.array([V[line & (np.abs(V[:, 2] - z) < 0.0012)][:, 1].min() for z in steps])
notch = np.array([shape[i] - 0.5 * (shape[i - 12:i].min() + shape[i + 1:i + 13].min()) for i in range(12, len(steps) - 13)])
lips = np.array([(eyes[0, 0] + eyes[1, 0]) / 2, shape[12 + notch.argmax()], steps[12 + notch.argmax()]])
ears = np.array([(lambda m: V[m][np.argmax(V[m][:, 0] * s)])(head & ~dark & (np.abs(V[:, 2] - eyes[:, 2].mean()) < 0.04)) for s in (1, -1)])
print(
    'his face: nose', np.round(nose, 4), 'eyes', np.round(eyes, 4).tolist(), 'mm apart', np.round(apart / MM, 1), 'lips meet at', np.round(lips, 4),
    'brows at', np.round(brows, 4), 'ears', np.round(ears, 3).tolist(), 'crown above the eyes', np.round(crown - eyes[:, 2].mean(), 4)
)

# What is what: 0 skin, 1 the briefs, 2 hair. Hair is what is dark and hangs together with the crown. Brows and
# beard are dark too: below the brows the way is shut in front of the ears, and below the ears everywhere.
lab = np.zeros(len(V), 'i8')
lab[dark & (V[:, 2] > 0.70) & (V[:, 2] < 1.02) & (np.abs(V[:, 0]) < 0.26)] = 1
may = dark & head & ((V[:, 2] > eyes[:, 2].mean() + 0.012) | (V[:, 1] > ears[:, 1].mean() - 0.012) & (V[:, 2] > ears[:, 2].min() - 0.035))
grown = may & (V[:, 2] > crown - 0.05)
while True:
    reached = np.zeros(len(V), bool)
    reached[E[grown[E[:, 0]] | grown[E[:, 1]]].ravel()] = True
    more = reached & may & ~grown
    if not more.any():
        break
    grown |= more
lab[grown] = 2
for _ in range(3):
    votes = np.zeros((len(lab), 3))
    np.add.at(votes, E[:, 0], np.eye(3)[lab[E[:, 1]]])
    np.add.at(votes, E[:, 1], np.eye(3)[lab[E[:, 0]]])
    votes[np.arange(len(lab)), lab] += 1.5
    lab = votes.argmax(1)
print('skin, briefs, hair:', np.bincount(lab, minlength=3), f'{time.time() - t0:.0f}s')

# Where he stands, front to back: halfway between where his eyes would lie as far ahead of the head's joint as
# those of the old character, and where his hips would lie around their joints as the old ones do.
ball = K['eyeL_v'].astype('f8')
trunk = lambda P: np.abs(P[:, 0]) < 0.22
hips = J[ix['LeftUpLeg']][2]
by = (ball[:, 1].min() - eyes[:, 1].mean(), middle(old, 2, hips, trunk(old))[1] - middle(V, 2, hips, trunk(V))[1])
ahead = (by[0] + by[1]) / 2
print(
    'moved ahead by', np.round(ahead, 4), ': his eyes ask for', np.round(by[0], 4), 'and his hips for', np.round(by[1], 4), '; his eyes are',
    np.round((eyes[:, 2].mean() - (ball[:, 2].min() + ball[:, 2].max()) / 2) / MM, 1), 'mm above the old ones'
)
for it in (V, R, M, eyes, lips, ears):
    it[..., 1] += ahead
nose = nose + [0, ahead, 0]

# His arms are shorter than the bones of the game. They are drawn out from the shoulder to the elbow and on to the
# wrist, each as far as its bone is long. The shoulder's joint lies on the arm where the bone from the chest ends.
arms = {}
for s in (1, -1):
    side = side_of(s)
    elbow, wrist = M[ix[side + 'ForeArm']][0] * s, M[ix[side + 'Hand']][0] * s
    arm = (R[:, 0] * s > elbow - 0.09) & (np.abs(R[:, 2] - M[ix[side + 'ForeArm']][2]) < 0.12)
    axis = [middle(R, 0, s * x, arm) for x in (elbow - 0.08, elbow, wrist)]
    far = np.linspace(0.05, 0.30, 2501)
    along = axis[1] + far[:, None] * unit(axis[0] - axis[1])
    shoulder = along[np.argmin(np.abs(np.linalg.norm(along - J[ix[side + 'Shoulder']], axis=1) - bone(side + 'Shoulder', side + 'Arm')))]
    arms[s] = (
        shoulder[0] * s, elbow, wrist, bone(side + 'Arm', side + 'ForeArm') / np.linalg.norm(axis[1] - shoulder),
        bone(side + 'ForeArm', side + 'Hand') / np.linalg.norm(axis[2] - axis[1]), axis
    )
    print(side, 'arm: shoulder, elbow and wrist at', np.round([shoulder[0] * s, elbow, wrist], 3), 'drawn out', np.round(arms[s][3:5], 3), 'times')


def longer(P):
    """The same body with arms as long as the bones. They get thicker by the root of what they get longer by, or
    they would look thinner than the user made them; the hands stay as they are."""
    out = P.copy()
    for s, (shoulder, elbow, wrist, upper, lower, axis) in arms.items():
        x = P[:, 0] * s
        ends = [shoulder, shoulder + (elbow - shoulder) * upper]
        ends.append(ends[1] + (wrist - elbow) * lower)
        new = np.where(x > wrist, x + ends[2] - wrist, np.interp(x, [shoulder, elbow, wrist], ends))
        thick = np.interp(x, [shoulder, shoulder + 0.05, elbow, wrist - 0.05, wrist], [1, upper ** 0.5, (upper ** 0.5 + lower ** 0.5) / 2, lower ** 0.5, 1])
        along = np.stack([np.interp(x, [it[0] * s for it in axis], [it[k] for it in axis]) for k in (1, 2)], 1)
        off = P[:, 1:] - along
        # only what lies around the arm, and not the chest below it
        thick = 1 + (thick - 1) * np.clip((0.12 - np.linalg.norm(off, axis=1)) / 0.04, 0, 1)
        out[:, 1:] = np.where((x > shoulder)[:, None], along + off * thick[:, None], out[:, 1:])
        out[:, 0] = np.where(x > shoulder, s * new, out[:, 0])
    return out


V, R, M = longer(V), longer(R), longer(M)


def turn(a, b):
    """The shortest turn that takes one way to the other."""
    a, b = (unit(a), unit(b))
    c = np.cross(a, b)
    k = np.array([[0, -c[2], c[1]], [c[2], 0, -c[0]], [-c[1], c[0], 0]])
    return np.eye(3) + k + k @ k / (1 + a @ b)


def reach_for(parent, child, at):
    """Turns a bone towards a place. It keeps its length."""
    p, c = (ix[parent], ix[child])
    Q[p] = turn(J[c] - J[p], np.asarray(at) - q[p])
    q[c] = q[p] + Q[p] @ (J[c] - J[p])


def quat(m):
    x = np.array([1 + m[0, 0] + m[1, 1] + m[2, 2], 1 + m[0, 0] - m[1, 1] - m[2, 2], 1 - m[0, 0] + m[1, 1] - m[2, 2], 1 - m[0, 0] - m[1, 1] + m[2, 2]])
    k = int(np.argmax(x))
    s = 2 * np.sqrt(x[k])
    return np.array({
        0: [s / 4, (m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s],
        1: [(m[2, 1] - m[1, 2]) / s, s / 4, (m[0, 1] + m[1, 0]) / s, (m[0, 2] + m[2, 0]) / s],
        2: [(m[0, 2] - m[2, 0]) / s, (m[0, 1] + m[1, 0]) / s, s / 4, (m[1, 2] + m[2, 1]) / s],
        3: [(m[1, 0] - m[0, 1]) / s, (m[0, 2] + m[2, 0]) / s, (m[1, 2] + m[2, 1]) / s, s / 4],
    }[k])


def times(a, b):
    w, x, y, z = np.moveaxis(a, -1, 0)
    w_, x_, y_, z_ = np.moveaxis(b, -1, 0)
    return np.stack([w * w_ - x * x_ - y * y_ - z * z_, w * x_ + x * w_ + y * z_ - z * y_, w * y_ - x * z_ + y * w_ + z * x_, w * z_ + x * y_ - y * x_ + z * w_], -1)


def dual(m, at, to):
    """x -> m (x - at) + to"""
    r = quat(m)
    r = -r if r[0] < 0 else r
    return (r, 0.5 * times(np.concatenate([[0], to - m @ at]), r))


def moved(P, W, duals):
    r = W @ np.array([d[0] for d in duals])
    e = W @ np.array([d[1] for d in duals])
    long = np.linalg.norm(r, axis=1, keepdims=True)
    r, e = r / long, e / long
    w, x = (r[:, :1], r[:, 1:])
    return P + 2 * np.cross(x, np.cross(x, P) + w * P) + 2 * (w * e[:, 1:] - e[:, :1] * x + np.cross(x, e[:, 1:]))


def twist(turned, about):
    """How far a turn twists around a way, when the rest of it is a swing across that way."""
    as_four = quat(turned)
    return 2 * np.arctan2(as_four[1:] @ about, as_four[0])


def spin(about, angle):
    """A turn around a way."""
    k = np.array([[0, -about[2], about[1]], [about[2], 0, -about[0]], [-about[1], about[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def evened(after, skin):
    """Where an arm came down, the skin under it was pushed together and lies in small folds. There every
    corner goes to the middle of its neighbours, again and again, until the folds are gone: most where the skin
    was pushed together most, and less and less around that, or there would be a step where it ends. All around
    the shoulder the model has the skin of somebody who holds his arms up, and that is evened out a little too."""
    a, b, c = skin.t.T
    area = lambda p: np.linalg.norm(np.cross(p[b] - p[a], p[c] - p[a]), axis=1)
    tight = np.zeros(len(after))
    np.maximum.at(tight, skin.t.ravel(), np.repeat(1 - ramp(area(after) / np.maximum(area(skin.p), 1e-15), 0.45, 0.80), 3))
    far = np.min([np.linalg.norm(after - rest[ix[side + 'Arm']], axis=1) for side in ('Left', 'Right')], 0)
    share = ramp(skin.even(tight * (1 - ramp(far, 0.13, 0.20)), 0.012)[:, 0], 0.05, 0.45)
    share = np.maximum(share, 0.4 * (1 - ramp(far, 0.11, 0.17)))[:, None]
    out = after.copy()
    for _ in range(90):
        out += share * (skin.even(out, 0) - out)
    return out, int((share > 0.5).sum())


def points(P, leg):
    """Where a foot points: 0 is straight ahead, more is further to his left."""
    sole = P[leg & (P[:, 2] < 0.05)]
    toes, heel = (sole[sole[:, 1] < np.percentile(sole[:, 1], 12)].mean(0), sole[sole[:, 1] > np.percentile(sole[:, 1], 88)].mean(0))
    return np.arctan2(toes[0] - heel[0], heel[1] - toes[1])


# The skeleton in the pose of the model. Hips, back, neck and head stay as they rest. Legs and arms reach for the
# joints of this body, which lie as far off the middle of a limb as in the old one.
q = J.copy()
Q = np.tile(np.eye(3), (B, 1, 1))
rest = J.copy()
frame = lambda m: (lambda y, x: np.stack([unit(x - y * (x @ y)), y, np.cross(unit(x - y * (x @ y)), y)], 1))(unit(m.mean(0)), m[0] - m[3])
hands = {}
for s in (1, -1):
    side = side_of(s)
    leg, old_leg = (V[:, 0] * s > 0.02) & (V[:, 2] < hips - 0.1), (old[:, 0] * s > 0.02) & (old[:, 2] < hips - 0.1)
    for parent, child, height in ((side + 'UpLeg', side + 'Leg', J[ix[side + 'Leg']][2]), (side + 'Leg', side + 'Foot', 0.12)):
        off = J[ix[child]] - middle(old, 2, height, old_leg)
        reach_for(parent, child, (middle(V, 2, height, leg) + off) * [1, 1, 0] + [0, 0, J[ix[child]][2]])
    foot, toes = ix[side + 'Foot'], ix[side + 'ToeBase']
    yaw = points(V, leg) - points(old, old_leg)
    c, z = np.cos(yaw), np.sin(yaw)
    Q[foot] = Q[toes] = np.array([[c, -z, 0], [z, c, 0], [0, 0, 1]])
    # The foot keeps its height, whatever the shin does.
    q[foot][2] = J[foot][2]
    q[toes] = q[foot] + Q[foot] @ (J[toes] - J[foot])
    arm = (R[:, 0] * s > arms[s][0]) & (np.abs(R[:, 2] - M[ix[side + 'ForeArm']][2]) < 0.12)
    elbow, wrist = M[ix[side + 'ForeArm']][0], M[ix[side + 'Hand']][0]
    axis = [middle(R, 0, x, arm) for x in (elbow - s * 0.08, elbow, wrist)]
    reach_for(side + 'Shoulder', side + 'Arm', axis[1] + unit(axis[0] - axis[1]) * bone(side + 'Arm', side + 'ForeArm'))
    reach_for(side + 'Arm', side + 'ForeArm', axis[1])
    reach_for(side + 'ForeArm', side + 'Hand', axis[2])
    # The hand: its turn from the four knuckles, as Meshy has them. Its fingers lie straight in it, and so they
    # rest: where their joints are in this hand is where their bones rest.
    hand = ix[side + 'Hand']
    slid = q[hand] - M[hand]
    Q[hand] = frame(np.array([M[ix[f'{side}Hand{f}1']] - M[hand] for f in four])) @ frame(np.array([J[ix[f'{side}Hand{f}1']] - J[hand] for f in four])).T
    for f in ('Thumb',) + four:
        last = hand
        for k in (1, 2, 3):
            b = ix[f'{side}Hand{f}{k}']
            Q[b] = Q[hand]
            q[b] = M[b] + slid
            hands[names[b]] = Q[hand].T @ (q[b] - q[last])
            last = b
        # where the finger ends: the furthest corner that its last bone holds
        way = unit(q[last] - q[par[last]])
        hands[f'{side}Hand{f}Tip'] = Q[hand].T @ (way * ((R[held[:, last] > 0.5] + slid - q[last]) @ way).max())
    print(
        side, 'knee', np.round(q[ix[side + 'Leg']], 3), 'ankle', np.round(q[foot], 3), 'foot turned', np.degrees(yaw).round(1), '; arm:',
        [np.round(q[ix[side + n]], 3).tolist() for n in ('Arm', 'ForeArm', 'Hand')], 'mm off the wrist', np.round(np.linalg.norm(q[hand] - axis[2]) / MM, 1),
        f'{time.time() - t0:.0f}s'
    )
# Both hands are the same, as in a mirror.
mirror = np.array([-1, 1, 1])
tips = {}
for f in ('Thumb',) + four:
    for k in (1, 2, 3, 'Tip'):
        own = (hands[f'LeftHand{f}{k}'] + hands[f'RightHand{f}{k}'] * mirror) / 2
        for side, way in (('Left', np.ones(3)), ('Right', mirror)):
            before = rest[ix[f'{side}Hand' if k == 1 else f'{side}Hand{f}{3 if k == "Tip" else k - 1}']]
            if k == 'Tip':
                tips[f'{side}Hand{f}Tip'] = before + own * way
            else:
                rest[ix[f'{side}Hand{f}{k}']] = before + own * way


# Into the rest pose: every corner goes back with its bones, turns mixed as quaternions, as the game does it.
# An arm twists all along its length and not in its joints alone: towards the elbow the upper arm is twisted
# more and more as the forearm is, and the forearm towards the wrist as the hand is.
back = [dual(Q[b].T, q[b], rest[b]) for b in range(B)]
goes = held.copy()
for s in (1, -1):
    for bone_, next_ in (('Arm', 'ForeArm'), ('ForeArm', 'Hand')):
        b, c = ix[side_of(s) + bone_], ix[side_of(s) + next_]
        way = unit(q[c] - q[b])
        angle = twist(Q[c] @ Q[b].T, way)
        share = held[:, b] * np.clip((R - q[b]) @ way / np.linalg.norm(q[c] - q[b]), 0, 1)
        goes[:, b] -= share
        goes = np.column_stack([goes, share])
        back.append(dual((spin(way, angle) @ Q[b]).T, q[b], rest[b]))
        print(side_of(s) + bone_, 'twisted by', np.degrees(angle).round(1), 'degrees where it ends')
# The fine mesh is held as the closest corner of the lighter one is, and evenly: if one corner went with other bones
# than the next, his skin would lie in lumps wherever a joint turned.
tree = tree_of(R)
closest = np.array([tree.find(p)[1] for p in V.tolist()])
skin = Skin(V, T)
goes = goes[closest]
turned = [b for b in range(goes.shape[1]) if b >= B or 'Hand' not in names[b][:-1]]
goes[:, turned] = skin.even(goes[:, turned], 0.014)
came = np.concatenate([moved(V[i:i + 65536], goes[i:i + 65536], back) for i in range(0, len(V), 65536)])
stands, folded = evened(came, skin)
# His muscles, on the bones as they rest.
grown, grew = stronger(stands, T, held[closest], rest, names, BULK)
stands, _ = evened(grown, Skin(stands, T))
if BULK > 0:
    stands = lowered(stands, T, held[closest][:, [i for i, it in enumerate(names) if 'Arm' in it or 'Hand' in it]].sum(1), BULK)
# The lighter copy goes wherever the closest place of the fine one has gone.
tree = tree_of(V)
own = np.array([tree.find(p)[1] for p in R.tolist()])
label = lab[own]
lies = moved(R, goes[own], back) + (stands - came)[own]
print('stronger by', BULK, ': his skin went out by mm, on average', np.round(grew.mean() / MM, 1), 'and most', np.round(grew.max() / MM, 1))
print('at rest: soles at mm', np.round(stands[:, 2].min() / MM, 1), ', tall', stands[:, 2].max().round(4), ', evened out under his arms:', folded, 'corners', f'{time.time() - t0:.0f}s')

# All later steps have him a little further back and to the left than he rests, as Tripo's model was.
np.savez(WORK + '/cut.npz', V=(stands + SHIFT).astype('f'), T=T.astype('i4'), uv=uv.astype('f'), C=(C + 0.5).astype('u1'), scale=scale)
np.savez(WORK + '/light_cut.npz', v=(stands + SHIFT).astype('f'), lab=lab)
np.savez(WORK + '/light.npz', v=(lies + SHIFT).astype('f'), t=light['t'].astype('i4'), lab=label)
np.savez(WORK + '/hands.npz', **{names[b]: rest[b] + SHIFT for b in range(B) if 'Hand' in names[b] and names[b][-1] in '123'}, **{k: v + SHIFT for k, v in tips.items()})
# The old body lies where this one does, bone for bone: fine.py lays its skin onto the new one from there.
X = np.zeros((4 * B, 3))
for b in range(B):
    X[4 * b:4 * b + 3] = np.eye(3)
    X[4 * b + 3] = J[b] + SHIFT
np.savez(WORK + '/laid.npz', X=X, P=old + SHIFT, guides=np.zeros((0, 3)))
np.savez(WORK + '/stand.npz', q=rest + SHIFT, Q=np.tile(np.eye(3), (B, 1, 1)), rest=rest)
np.savez(
    WORK + '/meshy.npz', v=(lies + SHIFT).astype('f'), W=held.astype('f'), nose=nose + SHIFT, eyes=eyes + SHIFT, lips=lips + SHIFT, ears=ears + SHIFT,
    brows=brows, crown=crown
)
s = show.Studio()
s.mesh(stands + SHIFT, T, show.linear(C))
marks = np.concatenate([[nose], eyes, [lips], ears]) + SHIFT
spike = np.array([[0, -0.012, 0], [0.0012, 0, 0], [-0.0012, 0, 0], [0, 0, 0.0012]])
s.mesh(
    (marks[:, None] + spike[None]).reshape(-1, 3), (np.arange(len(marks))[:, None, None] * 4 + np.array([[0, 1, 2], [0, 2, 3], [0, 3, 1]])[None]).reshape(-1, 3),
    np.tile([1.0, 0.0, 0.0], (len(marks) * 4, 1)), name='marks'
)
s.shoot('meshy', ['front', 'left', 'back', 'q1', 'handLf', 'handLo', 'armpit', 'torso', 'feet', 'face', 'face34', 'headside', 'headback'])
labels = show.Studio(flat=True)
labels.mesh(stands + SHIFT, T, np.array([[0.8, 0.6, 0.5], [0.1, 0.3, 0.9], [0.1, 0.8, 0.2]])[lab])
labels.shoot('meshy-labels', ['front', 'back', 'face', 'headside', 'headback'])
print('done', f'{time.time() - t0:.0f}s')
