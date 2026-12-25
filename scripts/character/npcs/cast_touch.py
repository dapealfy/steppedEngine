"""Retouches the pictures of the people in the story: lids without the lashes that were modelled
onto them, brows drawn hair by hair, no single hairs on the cheeks, and a neck of bare skin."""

import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

import cast_face as W
from match import COUNT, smooth

GREY = np.array([0.30, 0.55, 0.15])


def blurred(values, wide):
    return ndimage.gaussian_filter(values, [wide, wide] + [0] * (values.ndim - 2), mode="nearest", truncate=3.0)


def level(light):
    """How bright eyes find it."""
    return np.cbrt(np.maximum(light @ GREY, 0.0))


def mended(values, sure, wides):
    """The same with all that is not sure made up from what is around it: from close by, as far
    as there is something."""
    result = None
    for wide in sorted(wides, reverse=True):
        much = blurred(sure.astype(float), wide)
        own = blurred(np.where(sure[..., None], values, 0.0), wide) / np.maximum(much, 1e-6)[..., None]
        if result is None:
            result = own
        result += np.clip(much / 0.22, 0.0, 1.0)[..., None] * (own - result)
    return np.where(sure[..., None], values, result)


class Touch:
    """The picture of a head while it is worked on. `colours`, `relief` and `hair` change in place."""

    def __init__(self, head, colours, relief, hair, mix):
        self.head, self.fit, self.colours, self.relief, self.hair = head, head.fit, colours, relief, hair
        self.known = known = head.known
        part = np.full(known.shape, -1)
        part[known] = head.part[head.drawn]
        self.face = (part == 0) | (part == 1)
        self.at = np.zeros((*known.shape, 3))
        self.at[known] = head.at
        self.image = lambda values: self.spread(mix(head.of(values)))
        both = self.face[:, 1:] & self.face[:, :-1]
        # Pixels to a metre.
        self.scale = 1.0 / np.median(np.linalg.norm(np.diff(self.at, axis=1)[both], axis=1))
        shut = np.linalg.norm(head.moves.ways["shut"][:COUNT], axis=1)
        self.lids = self.image(shut / shut.max())
        self.lids[part != 0] = 0.0
        self.luck = np.random.default_rng(5)

    def spread(self, values):
        result = np.zeros(self.known.shape)
        result[self.known] = values
        return result

    def px(self, metres):
        return metres * self.scale

    def all(self):
        self.eyelids()
        self.lips()
        self.nostrils()
        self.slivers()
        self.crust()
        self.folds()
        self.brows()
        self.moustache()
        self.strays()
        self.neck()
        self.stubble()
        self.wisp()

    def eyelids(self):
        """What comes to light when the eyes shut was hidden in a fold, below modelled lashes."""
        base, fit = self.fit.base, self.fit
        rims = np.concatenate([rings[2] for rings in base.eyes])
        away = np.where(self.face, self.image(np.minimum(W.distance(fit.now, fit.edges, rims), 0.02)), 0.02)
        zone = smooth(0.16, 0.42, self.lids) * self.face
        near = blurred(((zone > 0.02) | (away < 0.010)).astype(float), self.px(0.006)) > 0.01
        sure = self.face & (zone < 0.02) & (self.hair < 0.15) & (away > 0.0042)
        skin = mended(self.colours, sure | ~near, self.px(np.array([0.0012, 0.0025, 0.005, 0.010])))
        # In the corners hardly anything moves, but there is shade of the modelled lashes, too.
        dark = smooth(0.92, 0.76, level(self.colours) / np.maximum(level(skin), 1e-3))
        zone = np.maximum(zone, np.maximum(dark, 0.6) * smooth(0.0090, 0.0045, away) * self.face)
        # Lashes grow out of a darker line.
        skin = skin * (1.0 - 0.42 * smooth(0.0016, 0.0002, away))[..., None]
        fold = 1.0 - 0.10 * smooth(0.30, 0.20, self.lids) * smooth(0.10, 0.18, self.lids)
        self.colours += zone[..., None] * (skin * fold[..., None] - self.colours)
        self.relief *= (1.0 - 0.9 * smooth(0.16, 0.42, self.lids) * self.face)[..., None]
        self.hair *= 1.0 - zone

    def brows(self):
        """Takes the modelled brows away, and draws each of their hairs anew where they were."""
        own = dict(dense=1.5, long=0.0085, wild=1.0, tone=0.3, light=1.0, thick=0.000115, apart=0.0065)
        if self.head.person["sex"] == "female":
            own.update(dense=1.0, long=0.0062, thick=0.000088)
        own.update(self.head.person.get("brows", {}))
        zone, roots = np.zeros(self.known.shape, bool), []
        for name in ("brow left", "brow right"):
            line = W.curve(self.fit.scan.at(self.fit.scan.marks[name]))
            low, high = line.min(0) - 0.018, line.max(0) + 0.018
            near = self.face & (self.at[..., 2] > 0.0) & (self.lids < 0.08)
            near &= ((self.at[..., :2] > low) & (self.at[..., :2] < high)).all(-1)
            # What is dark between them is a fold.
            near &= np.abs(self.at[..., 0] - self.fit.now[W.BRIDGE, 0]) > own["apart"]
            far, index = cKDTree(line).query(self.at[near][:, :2])
            above = self.at[near][:, 1] - line[index, 1]
            mine = self.masked(near, ((above > -0.0150) & (above < 0.0085) & (far < 0.0150)).astype(float)) > 0.5
            zone |= mine
            roots.append((line, mine, self.masked(near, np.linspace(0.0, 1.0, len(line))[index])))
        # What is darker or greyer than the skin around it is hair.
        wides = self.px(np.array([0.002, 0.004, 0.008, 0.016]))
        around = blurred(zone.astype(float), self.px(0.010)) > 0.002
        skin = mended(self.colours, self.face & ~zone & (self.hair < 0.2) & (self.lids < 0.5) | ~around, wides)
        fine = blurred(self.colours, self.px(0.0005))
        dark = 1.0 - level(fine) / np.maximum(level(skin), 1e-3)
        old = np.maximum(smooth(0.07, 0.30, dark), blurred(self.hair, self.px(0.0005))) * zone
        gone = zone & (ndimage.distance_transform_edt(old <= 0.10) < self.px(0.0022))
        tones = self.colours[(old > 0.85) & gone]
        tones = tones if len(tones) > 200 else self.colours[gone]
        order = np.argsort(tones @ GREY)
        tone = own["light"] * tones[order[int(own["tone"] * (len(order) - 1))]]
        skin = mended(self.colours, self.face & ~gone & (self.hair < 0.2) & (self.lids < 0.5) | ~around, wides)
        soft = np.clip(blurred(gone.astype(float), self.px(0.0004)) * 1.6 - 0.3, 0.0, 1.0) * around
        self.colours += soft[..., None] * (skin - self.colours)
        calm = blurred(self.relief, self.px(0.0022)) * 0.45
        self.relief += soft[..., None] * (calm - self.relief)
        self.hair *= 1.0 - soft
        cover = np.zeros(self.known.shape)
        for line, mine, along in roots:
            self.grow(line, blurred(old * mine, self.px(0.0006)) * mine, along, own, tone, cover)
        # Below them lie more than one can tell apart, and their shade.
        wide = blurred(cover, self.px(0.0010))
        self.colours += (0.42 * wide)[..., None] * (0.35 * self.colours + 0.65 * tone - self.colours)
        down, right = np.gradient(blurred(cover, 0.5))
        self.relief -= 0.20 * np.stack([right, down], -1)
        self.hair[:] = np.maximum(self.hair, 0.8 * np.clip(np.maximum(cover, 0.5 * wide), 0.0, 1.0))

    def lips(self):
        """Where lips met there was a light line, or a dark one."""
        base, fit = self.fit.base, self.fit
        away = self.image(np.minimum(W.distance(fit.now, fit.edges, base.mouth[1]), 0.02))
        away = np.where(self.face, away, 0.02)
        red = lambda light: np.cbrt(np.maximum(light[..., 0], 0.0)) - np.cbrt(np.maximum(light[..., 1], 0.0))
        lip = self.head.lip
        like = (red(self.colours) > red(lip) - 0.035) & (np.abs(level(self.colours) / level(lip) - 1.0) < 0.22) & (self.hair < 0.25)
        sure = self.face & like & (away > 0.0012) & (away < 0.0060)
        near = blurred((away < 0.0045).astype(float), self.px(0.003)) > 0.01
        if sure.sum() < 400:
            return
        skin = mended(self.colours, sure | ~near, self.px(np.array([0.0008, 0.0016, 0.0035, 0.008])))
        much = smooth(0.0036, 0.0020, away) * self.face * (1.0 - smooth(0.3, 0.7, self.hair) * smooth(0.0008, 0.0016, away))
        self.colours += much[..., None] * (skin - self.colours)

    def nostrils(self):
        """The holes of a nose were modelled flat, but nobody sees the end of them."""
        head = self.head
        eyes = 0.5 * (self.fit.balls[0].middle + self.fit.balls[1].middle)
        hole = self.spread(head.nostrils(head.at - eyes)) * self.face
        deep = hole * smooth(0.86, 0.62, level(self.colours) / level(head.skin[None])[0])
        # Whatever is grey in there, as white hair would be, is as dark.
        warm = lambda light: (light[..., 0] - light[..., 2]) / np.maximum(light[..., 0], 1e-4)
        deep = np.maximum(deep, hole * np.maximum(smooth(0.72, 0.45, warm(self.colours) / warm(head.skin)), smooth(0.25, 0.5, self.hair)))
        self.hair *= 1.0 - deep
        self.colours += deep[..., None] * (np.minimum(self.colours, 0.5 * head.skin) - self.colours)
        deep = blurred(deep, self.px(0.0004))
        self.colours *= (1.0 - 0.85 * deep)[..., None]
        self.relief *= (1.0 - 0.9 * deep)[..., None]

    def bare(self):
        """Where nothing grows on the skin of the face, without the lids."""
        return smooth(0.45, 0.15, blurred(self.hair, self.px(0.0005))) * self.face * (1.0 - smooth(0.1, 0.3, self.lids))

    def folds(self):
        """Foreheads and cheeks were modelled as if everybody was old: cast.json says how much of
        their folds stays. Pores are finer than that, and stay."""
        much = self.head.person.get("folds", 1.0)
        if much == 1.0:
            return
        skin, wide = self.bare(), self.px(0.0007)
        sure = (skin > 0.4)[..., None]
        low = blurred(np.where(sure, self.relief, 0.0), wide) / np.maximum(blurred(sure[..., 0].astype(float), wide), 1e-4)[..., None]
        self.relief -= (1.0 - much) * skin[..., None] * low

    def slivers(self):
        """The models have slivers that look the wrong way, which would lie on smooth skin like
        scratches. Nothing on foreheads, cheeks and necks is as steep, but next to eyes, ears, the
        wings of a nose and lips there are real folds."""
        base, fit = self.fit.base, self.fit
        far = lambda begin, metres: self.image(np.minimum(W.distance(fit.now, fit.edges, begin), 0.06)) > metres
        ears = [np.linalg.norm(self.at - fit.now[W.EAR[2]] * np.array([side, 1.0, 1.0]), axis=-1) for side in (1.0, -1.0)]
        open_skin = self.face & (np.minimum(*ears) > 0.036) & (blurred(self.hair, self.px(0.0010)) < 0.12)
        open_skin &= far(np.concatenate([rings[2] for rings in base.eyes]), 0.017) & far(np.asarray(base.mouth[1]), 0.010)
        open_skin &= np.linalg.norm((self.at - fit.now[W.UNDER_NOSE] - [0.0, 0.012, 0.0]) / [0.030, 0.026, 0.060], axis=-1) > 1.0
        steep = np.linalg.norm(self.relief, axis=-1)
        bad = ndimage.distance_transform_edt(~(open_skin & (steep > 0.50))) < 2.6
        if bad.any():
            near = blurred(bad.astype(float), self.px(0.004)) > 0.0005
            calm = mended(self.relief, self.face & ~bad | ~near, self.px(np.array([0.0008, 0.0018, 0.004])))
            much = np.clip(1.6 * blurred(bad.astype(float), 1.2), 0.0, 1.0) * self.face
            self.relief += much[..., None] * (calm - self.relief)
        steep = np.maximum(np.linalg.norm(self.relief, axis=-1), 1e-6)
        self.relief *= np.where(open_skin, np.minimum(1.0, 0.36 / steep), 1.0)[..., None]

    def crust(self):
        """Skin that was modelled as if it peeled gets softer: cast.json says how steep its fine
        details may stay."""
        most = self.head.person.get("rough")
        if most is None:
            return
        skin = self.bare()
        sure = skin > 0.4
        share = lambda wide: np.maximum(blurred(sure.astype(float), wide), 1e-4)[..., None]
        low = blurred(np.where(sure[..., None], self.relief, 0.0), self.px(0.0016)) / share(self.px(0.0016))
        fine = self.relief - low
        size = np.linalg.norm(fine, axis=-1, keepdims=True)
        # Wrinkles are wider than that, and stay.
        calm = 0.92 * low + fine * most / np.sqrt(most**2 + size**2)
        self.relief += skin[..., None] * (calm - self.relief)
        low = blurred(np.where(sure[..., None], self.colours, 0.0), self.px(0.0024)) / share(self.px(0.0024))
        much = np.clip((self.colours @ GREY) / np.maximum(low @ GREY, 1e-5), 0.80, 1.07)[..., None]
        self.colours += skin[..., None] * (0.72 * low * much + 0.28 * np.minimum(self.colours, 1.15 * low) - self.colours)

    def moustache(self):
        """Combs a moustache: strands over the clumps that were modelled, and beyond their edges."""
        own = self.head.person.get("moustache")
        if not own:
            return
        own = dict(dense=2.2, long=0.0100, wild=1.0, tone=0.35, thick=0.000125, bend=0.30, grey=0.0) | own
        off = self.at - self.fit.now[W.UNDER_NOSE]
        zone = self.face & (np.abs(off[..., 0]) < 0.050) & (off[..., 1] < 0.004) & (off[..., 1] > -0.040) & (off[..., 2] > -0.045)
        if "ends" in own:
            self.shortened(off, zone, own["ends"])
        hair = blurred(self.hair * zone, self.px(0.0004)) * zone
        solid = hair > 0.6
        tones = self.colours[solid]
        if len(tones) < 500:
            return
        order = np.argsort(tones @ GREY)
        tone = tones[order[int(own["tone"] * (len(order) - 1))]]
        # Painted lights make it look wet.
        usual = np.median(tones @ GREY)
        much = np.maximum(self.colours @ GREY, 1e-5) / usual
        calm = np.where(much > 1.0, 1.0 + 0.35 * (much - 1.0), much)[..., None] * usual * (tone / (tone @ GREY))
        self.colours += (0.75 * smooth(0.4, 0.9, hair))[..., None] * (calm - self.colours)
        # At its ends it goes over the corners of the mouth, where nothing of the model was kept.
        ends = np.minimum(*(np.linalg.norm(self.at - it, axis=-1) for it in self.fit.now[self.fit.base.mouth[1][[10, 28]]]))
        filled = smooth(0.40, 0.60, blurred(self.hair * zone, self.px(0.0014))) * (1.0 - self.hair) * smooth(0.0065, 0.0050, ends) * zone
        self.colours += filled[..., None] * (0.8 * tone - self.colours)
        self.hair[:] = np.maximum(self.hair, filled)
        dense = blurred(self.hair * zone, self.px(0.0011)) * zone
        dense = smooth(0.12, 0.60, dense) * zone
        count = int(dense.sum() / self.scale**2 * 1e6 * own["dense"])
        chance = np.cumsum(dense.ravel())
        rows, columns = np.unravel_index(np.searchsorted(chance, self.luck.uniform(0.0, chance[-1], count)), dense.shape)
        x, y = off[rows, columns, 0], off[rows, columns, 1]
        # Parted below the nose, and combed outwards.
        aside = np.sign(x + self.luck.normal(0.0, 0.0008, count))
        t = np.clip(np.abs(x) / 0.034, 0.0, 1.0)
        lean = -(80.0 - 46.0 * t**0.8) + self.luck.normal(0.0, 8.0 * own["wild"], count)
        long = own["long"] * self.luck.uniform(0.60, 1.15, count) * (0.75 + 0.35 * t)
        bright = np.exp(self.luck.normal(0.0, 0.38, count))
        silver = np.array([0.13, 0.125, 0.119])
        cover = np.zeros(self.known.shape)
        for it in np.argsort(y + 0.003 * self.luck.random(count)):
            colour = silver * self.luck.uniform(0.6, 1.3) if self.luck.random() < own["grey"] else tone * bright[it]
            self.hair_at(rows[it], columns[it], np.array([aside[it], 0.0]), np.radians(lean[it]), long[it], own, colour, cover)
        down, right = np.gradient(blurred(cover, 0.5))
        self.relief -= 0.45 * np.stack([right, down], -1)
        self.hair[:] = np.maximum(self.hair, 0.9 * np.clip(cover, 0.0, 1.0))

    def wisp(self):
        """The few soft hairs that a young man has at his chin, and lets grow."""
        own = self.head.person.get("wisp")
        if own is None:
            return
        own = dict(count=150, long=0.0080, thick=0.000085, bend=0.16, wide=0.0085, tone=[0.030, 0.021, 0.015]) | own
        tip, low = self.fit.now[W.CHIN_TIP], self.fit.now[W.CHIN]
        x, y, z = (self.at - [0.5 * (tip[0] + low[0]), 0.0, 0.0]).transpose(2, 0, 1)
        # From the front of the chin down to where it goes back below it.
        dense = np.exp(-((x / own["wide"]) ** 2)) * smooth(tip[1] + 0.001, tip[1] - 0.007, y) * smooth(low[2] - 0.020, low[2] - 0.008, z)
        dense = dense * self.face * (np.abs(x) < 2.2 * own["wide"]) * (y > low[1] - 0.012)
        chance = np.cumsum(dense.ravel())
        count = own["count"]
        rows, columns = np.unravel_index(np.searchsorted(chance, self.luck.uniform(0.0, chance[-1], count)), dense.shape)
        cover, tone = np.zeros(self.known.shape), np.array(own["tone"], float)
        for row, column in zip(rows, columns):
            aside = np.sign(x[row, column] + self.luck.normal(0.0, 0.002)) or 1.0
            lean = np.radians(-90.0 + 26.0 * abs(x[row, column]) / own["wide"] * 0.5 + self.luck.normal(0.0, 13.0))
            long = own["long"] * self.luck.uniform(0.45, 1.25)
            self.hair_at(row, column, np.array([aside, 0.0]), lean, long, own, tone * np.exp(self.luck.normal(0.0, 0.25)), cover)
        down, right = np.gradient(blurred(cover, 0.5))
        self.relief -= 0.20 * np.stack([right, down], -1)
        self.hair[:] = np.maximum(self.hair, 0.7 * np.clip(cover, 0.0, 1.0))

    def stubble(self):
        """A beard of a few days: short hairs all over the jaw, the chin and the upper lip, and the shade
        of those that have not come out yet."""
        own = self.head.person.get("stubble")
        if own is None:
            return
        # Hairs to a square millimetre, and what share of them is grey.
        own = dict(dense=0.42, long=0.0026, thick=0.000095, bend=0.10, tone=[0.016, 0.012, 0.010], grey=0.2, silver=[0.30, 0.29, 0.275], shade=0.20, cheeks=0.0, neck=0.034) | own
        base, now = self.fit.base, self.fit.now
        x, y, z = self.at.transpose(2, 0, 1)
        corner = now[base.mouth[1][[10, 28]]].mean(0)[1]
        nose, chin, ear = now[W.UNDER_NOSE], now[W.CHIN], now[list(W.EAR)]
        aside = np.abs(x - nose[0])
        # Around the head, in degrees from the middle of the face: it begins below the nose, goes down
        # beside the mouth, and up again to the hair in front of the ears.
        turn = np.degrees(np.arctan2(aside, z - ear[1, 2] + 0.012))
        front = np.degrees(np.arctan2(abs(ear[1, 0]), 0.012))
        upper = np.interp(turn / front, [0.0, 0.16, 0.24, 0.32, 0.45, 0.62, 0.78, 0.90, 1.0], np.array([0.0, 0.0, -0.004, -0.013, -0.012, 0.004, 0.018, 0.034, 0.046]) + [0.0, 0.0, 0.0, *(own["cheeks"] * np.ones(3)), 0.0, 0.0, 0.0])
        upper = upper + np.interp(turn / front, [0.0, 0.32, 0.62, 1.0], [nose[1] - 0.0012, corner + 0.016, corner + 0.008, corner + 0.004])
        lower = np.interp(turn / front, [0.0, 0.35, 0.75, 1.0], [chin[1] - own["neck"], chin[1] - own["neck"] + 0.004, chin[1] + 0.004, corner - 0.012])
        dense = smooth(0.0, 0.007, upper - y) * smooth(0.0, 0.016, y - lower) * smooth(1.10, 0.97, turn / front) * self.face
        # Least of it grows beside the mouth and high on the cheeks, most on the chin and the lip.
        most = np.maximum(smooth(0.030, 0.016, aside) * smooth(0.0, 0.004, nose[1] - y), smooth(0.75, 0.95, turn / front))
        dense = dense * (0.62 + 0.38 * most)
        inside = np.zeros(COUNT)
        inside[base.inside_of(base.mouth[5], base.mouth[1][0])] = 1.0
        dense = dense * smooth(0.55, 0.15, self.image(inside)) * smooth(0.5, 0.2, self.hair)
        # Not evenly: skin shows here and there.
        patchy = blurred(self.luck.normal(size=self.known.shape), self.px(0.0045))
        dense = dense * np.clip(1.0 + 0.22 * patchy / patchy.std(), 0.45, 1.5)
        shade = np.clip(own["shade"] * blurred(dense, self.px(0.0012)), 0.0, 0.8)[..., None]
        self.colours += shade * (self.colours * np.array([0.42, 0.47, 0.53]) - self.colours)
        count, chance = int(dense.sum() / self.scale**2 * 1e6 * own["dense"]), np.cumsum(dense.ravel())
        rows, columns = np.unravel_index(np.searchsorted(chance, self.luck.uniform(0.0, chance[-1], count)), dense.shape)
        cover, tone, silver = np.zeros(self.known.shape), np.array(own["tone"], float), np.array(own["silver"], float)
        grey = own["grey"] * np.interp(aside[rows, columns], [0.0, 0.020, 0.045], [1.35, 1.1, 0.75])
        for it, (row, column) in enumerate(zip(rows, columns)):
            way = np.sign(x[row, column] - nose[0] + self.luck.normal(0.0, 0.004)) or 1.0
            lean = np.radians(-78.0 + self.luck.normal(0.0, 24.0))
            colour = (silver if self.luck.random() < grey[it] else tone) * np.exp(self.luck.normal(0.0, 0.25))
            self.hair_at(row, column, np.array([way, 0.0]), lean, own["long"] * self.luck.uniform(0.45, 1.2), own, colour, cover, steps=4)
        down, right = np.gradient(blurred(cover, 0.5))
        self.relief -= 0.16 * np.stack([right, down], -1)
        self.hair[:] = np.maximum(self.hair, 0.45 * np.clip(cover, 0.0, 1.0))
        print(f"  {count} hairs of stubble")

    def shortened(self, off, zone, ends):
        """Skin around the corners of a mouth, over which a thin moustache was only smeared. It ends at this
        share of the way to them."""
        base, now = self.fit.base, self.fit.now
        corners = now[base.mouth[1][[10, 28]]]
        far = np.minimum(*(np.linalg.norm(self.at - it, axis=-1) for it in corners))
        aside = np.abs(off[..., 0]) / np.abs(corners[:, 0] - now[W.UNDER_NOSE, 0]).mean()
        inside = np.zeros(COUNT)
        inside[base.inside_of(base.mouth[5], base.mouth[1][0])] = 1.0
        lip = self.image(inside)
        gone = smooth(ends - 0.05, ends + 0.05, aside) * smooth(0.020, 0.015, far) * smooth(0.6, 0.3, lip) * zone
        # Its picture has a seam there, so what is around it is looked for on the head itself.
        clear = ndimage.distance_transform_edt(self.hair < 0.12) > self.px(0.0030)
        sure = np.flatnonzero(self.face & clear & (gone == 0.0) & (lip < 0.05) & (far < 0.040))
        sure = self.luck.choice(sure, min(len(sure), 6000), replace=False)
        apart, near = cKDTree(self.at.reshape(-1, 3)[sure]).query(self.at[gone > 0.0], k=80, workers=2)
        much = 1.0 / (apart**2 + 0.003**2) ** 2
        skin = np.einsum("nk,nkc->nc", much, self.colours.reshape(-1, 3)[sure][near]) / much.sum(1, keepdims=True)
        self.colours[gone > 0.0] += gone[gone > 0.0][:, None] * (skin - self.colours[gone > 0.0])
        self.relief *= (1.0 - 0.8 * gone)[..., None]
        self.hair *= 1.0 - gone

    def masked(self, where, values):
        result = np.zeros(self.known.shape)
        result[where] = values
        return result

    def grow(self, line, dense, along, own, tone, cover):
        """Draws the hairs of one brow. `along` says how far from the nose to the temple a place is."""
        area = dense.sum() / self.scale**2 * 1e6
        count = int(area * own["dense"])
        if count < 20:
            return
        chance = np.cumsum(dense.ravel())
        spots = np.searchsorted(chance, self.luck.uniform(0.0, chance[-1], count))
        rows, columns = np.unravel_index(spots, dense.shape)
        s = along[rows, columns]
        # How high in the brow each grows, from its lower edge to the upper one.
        height = self.at[..., 1] - np.interp(along, np.linspace(0.0, 1.0, len(line)), line[:, 1])
        bins = np.linspace(0.0, 1.0, 9)
        edges = []
        for it in bins:
            mine = (dense > 0.35) & (np.abs(along - it) < 0.09)
            edges.append(np.quantile(height[mine], [0.08, 0.92]) if mine.sum() > 30 else [np.nan, np.nan])
        edges = np.array(edges)
        for it in range(2):
            good = np.isfinite(edges[:, it])
            edges[:, it] = np.interp(bins, bins[good], edges[good, it]) if good.any() else (-0.006, 0.002)[it]
        under, over = (np.interp(s, bins, edges[:, it]) for it in range(2))
        high = np.clip(2.0 * (height[rows, columns] - under) / np.maximum(over - under, 0.002) - 1.0, -1.0, 1.0)
        lean = np.interp(s, [0.0, 0.10, 0.28, 0.55, 1.0], [74.0, 54.0, 27.0, 10.0, -1.0])
        lean = lean - high * np.interp(s, [0.0, 0.3, 0.7, 1.0], [6.0, 19.0, 17.0, 8.0]) + self.luck.normal(0.0, 7.0 * own["wild"], count)
        long = own["long"] * np.interp(s, [0.0, 0.25, 0.7, 1.0], [0.72, 1.0, 1.0, 0.70]) * self.luck.uniform(0.62, 1.16, count)
        slope = np.gradient(line, axis=0)
        slope /= np.linalg.norm(slope, axis=1, keepdims=True)
        out = slope[np.clip((s * (len(line) - 1)).astype(int), 0, len(line) - 1)]
        bright = np.clip(self.luck.normal(1.0, 0.22, count), 0.45, 1.8)
        order = np.argsort(-high + 0.4 * self.luck.random(count))
        for it in order:
            self.hair_at(rows[it], columns[it], out[it], np.radians(lean[it]), long[it], own, tone * bright[it], cover)

    def hair_at(self, row, column, out, lean, long, own, colour, cover, steps=9):
        tall, wide = cover.shape
        reach = 3
        a, b = max(row - reach, 0), min(row + reach, tall - 1)
        c, d = max(column - reach, 0), min(column + reach, wide - 1)
        if not (self.face[a, column] and self.face[b, column] and self.face[row, c] and self.face[row, d]):
            return
        down = (self.at[b, column] - self.at[a, column]) / (b - a)
        right = (self.at[row, d] - self.at[row, c]) / (d - c)
        side = np.cross(right, down)
        side /= max(np.linalg.norm(side), 1e-12)
        side *= np.sign(side[2]) or 1.0
        ahead = np.array([out[0], out[1], 0.0])
        ahead -= side * (ahead @ side)
        ahead /= np.linalg.norm(ahead)
        up = np.cross(side, ahead)
        up *= np.sign(up[1]) or 1.0
        t = np.linspace(0.0, 1.0, steps)
        angle = lean * (1.0 + own.get("bend", -0.32) * t)
        step = long / (steps - 1)
        path = np.cumsum(np.column_stack([np.cos(angle), np.sin(angle)]) * step, 0) - step * np.array([np.cos(lean), np.sin(lean)])
        way = path[:, :1] * ahead + path[:, 1:] * up
        turn = np.linalg.pinv(np.column_stack([down, right]))
        spots = way @ turn.T + [row, column]
        low = np.maximum(np.floor(spots.min(0)).astype(int) - 2, 0)
        far = np.minimum(np.ceil(spots.max(0)).astype(int) + 3, [tall, wide])
        if (far - low < 2).any() or (far - low > 90).any():
            return
        y, x = np.mgrid[low[0] : far[0], low[1] : far[1]]
        p = np.stack([y, x], -1)[:, :, None].astype(float)
        from_, on = spots[:-1], spots[1:] - spots[:-1]
        share = np.clip(((p - from_) * on).sum(-1) / np.maximum((on * on).sum(-1), 1e-9), 0.0, 1.0)
        away = np.linalg.norm(p - from_ - share[..., None] * on, axis=-1)
        best = away.argmin(-1)
        near = np.take_along_axis(away, best[..., None], -1)[..., 0]
        s = (best + np.take_along_axis(share, best[..., None], -1)[..., 0]) / (steps - 1)
        # Thicker at the root, and thinner than a pixel, so that it only covers some of it.
        thick = self.px(own["thick"]) * np.minimum(1.0, 0.55 + 2.2 * s) * (1.0 - s**2.2) ** 0.8
        much = np.clip(0.886 * 1.35 * thick * np.exp(-0.5 * (near / 0.45) ** 2), 0.0, 1.0) * self.face[low[0] : far[0], low[1] : far[1]]
        window = (slice(low[0], far[0]), slice(low[1], far[1]))
        self.colours[window] += much[..., None] * (colour - self.colours[window])
        cover[window] = 1.0 - (1.0 - cover[window]) * (1.0 - much)

    def strays(self):
        """Single hairs that lie on bare skin look like scratches."""
        fit = self.fit
        below = fit.now[W.UNDER_NOSE]
        bright = level(self.colours)
        size = int(round(self.px(0.0017))) | 1
        thin = ndimage.grey_closing(bright, size=(size, size)) - bright
        # Pieces of the picture have edges that are none.
        within = ndimage.distance_transform_edt(self.face) > self.px(0.0019)
        spots = within & (thin > 0.050)
        # Not where hair, lips, lids and nostrils are.
        busy = blurred(((self.hair > 0.35) & self.face).astype(float), self.px(0.0016)) > 0.22
        mouth = self.image(smooth(0.007, 0.003, np.minimum(W.distance(fit.now, fit.edges, np.concatenate(fit.base.mouth[1:6])), 0.05)))
        nose = np.linalg.norm((self.at - fit.now[W.UNDER_NOSE] - [0.0, 0.004, -0.006]) / [0.024, 0.014, 0.020], axis=-1) < 1.0
        eyes = np.concatenate([rings[2] for rings in fit.base.eyes])
        lids = self.image(smooth(0.007, 0.004, np.minimum(W.distance(fit.now, fit.edges, eyes), 0.05)))
        spots &= ~busy & (mouth < 0.3) & ~nose & (lids < 0.3) & (self.lids < 0.05)
        wanted = np.zeros_like(spots)
        for x, y, size in self.head.person.get("mend", []):
            # Somewhere below the nose, and how far around that.
            wanted |= self.face & (np.hypot(self.at[..., 0] - below[0] - x, self.at[..., 1] - below[1] - y) < size) & (self.at[..., 2] > below[2] - 0.05)
        spots |= wanted
        label, count = ndimage.label(spots, np.ones((3, 3)))
        if not count:
            return
        area = np.bincount(label.ravel()) / self.scale**2 * 1e6
        named = np.zeros(count + 1, bool)
        named[np.unique(label[wanted])] = True
        small = (area > 0.25) & (area < 14.0) | (area > 14.0) & (area < 400.0) & named
        small[0] = False
        gone = ndimage.distance_transform_edt(~small[label]) < max(self.px(0.0004), 1.5)
        sure = self.face & ~gone
        near = blurred(gone.astype(float), self.px(0.004)) > 0.0005
        skin = mended(self.colours, sure | ~near, self.px(np.array([0.0008, 0.0018, 0.004])))
        much = np.clip(1.7 * blurred(gone.astype(float), self.px(0.0004)), 0.0, 1.0) * self.face
        self.colours += much[..., None] * (skin - self.colours)
        self.relief += much[..., None] * (0.8 * blurred(self.relief, self.px(0.0014)) - self.relief)
        self.hair *= 1.0 - much

    def neck(self):
        """Hair that hangs onto the neck is painted on it nowhere: the cut goes through there."""
        above = self.spread(self.head.above_drawn)
        # A beard goes on below the jaw.
        ear = self.fit.now[W.EAR[2], 2]
        begin = np.where(self.at[..., 2] > ear, 0.016, 0.042) if self.head.person.get("beard") else np.full(above.shape, 0.042)
        low = self.face & (above < begin)
        bright = level(self.colours)
        usual = np.median(bright[low & (self.hair < 0.08)])
        bad = low & ((self.hair > 0.08) | (bright < 0.80 * usual))
        bad = low & (ndimage.distance_transform_edt(~bad) < self.px(0.0015))
        if not bad.any():
            return
        fixed = mended(self.colours, low & ~bad, self.px(np.array([0.003, 0.008, 0.02, 0.05])))
        much = np.where(bad, smooth(begin, begin - 0.006, above), 0.0)
        self.colours += much[..., None] * (fixed - self.colours)
        self.relief *= (1.0 - much)[..., None]
        self.hair *= 1.0 - much
