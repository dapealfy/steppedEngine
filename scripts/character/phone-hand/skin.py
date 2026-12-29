"""Paints the skin: its colour without any light in it, its bumps, and how rough it is. Every pixel asks
relief.py what lies where it is on the arm at rest, so that nothing shows where two pieces of the pictures
meet."""

import io
import json
import os
import struct
import subprocess
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "npcs"))

import surface as F

from arm import FINGERS, NAMES, Arm, smooth, unit
from glbfile import tangents
from mesh import normals_of
from relief import NAILS, Relief, bell, cloudy, lot, noise, to_line

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
SOFT = lambda *it: np.array(it, float)


def his_skin():
    """The colour of his right forearm and hand, as light from 0 to 1, out of his own file."""
    import bpy

    with open(os.path.join(ROOT, "assets", "people", "kupang.glb"), "rb") as file:
        data = file.read()
    long = struct.unpack("<I", data[12:16])[0]
    about, data = json.loads(data[20 : 20 + long]), data[28 + long :]
    kinds, wide = {5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1"}, {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}

    def numbers(index):
        it = about["accessors"][index]
        view = about["bufferViews"][it["bufferView"]]
        return np.frombuffer(data, kinds[it["componentType"]], it["count"] * wide[it["type"]], view.get("byteOffset", 0) + it.get("byteOffset", 0)).reshape(-1, wide[it["type"]])

    first = about["meshes"][0]["primitives"][0]
    uv, bones, much = (numbers(first["attributes"][it]) for it in ("TEXCOORD_0", "JOINTS_0", "WEIGHTS_0"))
    names = [about["nodes"][it]["name"] for it in about["skins"][0]["joints"]]
    main = np.array(names)[bones[np.arange(len(bones)), much.argmax(1)]]
    image = about["images"][about["textures"][about["materials"][first["material"]]["pbrMetallicRoughness"]["baseColorTexture"]["index"]]["source"]]
    view = about["bufferViews"][image["bufferView"]]
    path = os.path.join(bpy.app.tempdir, "his-skin.png")
    with open(path, "wb") as file:
        file.write(data[view.get("byteOffset", 0) :][: view["byteLength"]])
    picture = bpy.data.images.load(path)
    size = picture.size
    pixels = np.empty(size[0] * size[1] * 4, np.float32)
    picture.pixels.foreach_get(pixels)
    pixels = pixels.reshape(size[1], size[0], 4)[::-1, :, :3]
    os.remove(path)
    result = []
    for part in ("RightForeArm", "RightHand"):
        own = uv[main == part]
        spots = pixels[np.clip((own[:, 1] * size[1]).astype(int), 0, size[1] - 1), np.clip((own[:, 0] * size[0]).astype(int), 0, size[0] - 1)]
        result.append(np.median(F.linear(spots * 255.0), 0))
    return np.array(result).astype(float)


def blurred(picture, wide):
    """A picture evened out over so many pixels."""
    if wide <= 0.0:
        return picture
    high, across = picture.shape
    a, b = np.fft.fftfreq(high)[:, None], np.fft.rfftfreq(across)[None]
    return np.fft.irfft2(np.fft.rfft2(picture) * np.exp(-2.0 * (np.pi * wide) ** 2 * (a * a + b * b)), s=picture.shape)


def drawn(flat, size, rings=2):
    """Which triangle each pixel belongs to and how much its second and third corner have in it. Around each
    piece some rings of pixels belong to the triangles beside them, which go on there: that way a seam
    shows neither in the colours nor in the bumps."""
    face, share = F.drawn(flat / size, (size, size))
    a, u, v = flat[:, 0] - 0.5, flat[:, 1] - flat[:, 0], flat[:, 2] - flat[:, 0]
    whole = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
    whole = np.where(np.abs(whole) < 1e-9, 1e-9, whole)

    def give(y, x, own):
        px, py = x - a[own, 0], y - a[own, 1]
        face[y, x] = own
        share[y, x] = np.stack([(px * v[own, 1] - py * v[own, 0]) / whole[own], (u[own, 0] * py - u[own, 1] * px) / whole[own]], 1)

    # Triangles too small to have the middle of a pixel in them get the one that they lie in, if it is free.
    missing = np.setdiff1d(np.flatnonzero(np.abs(whole) > 0.02), face)
    at = np.clip(flat[missing].mean(1).astype(int), 0, size - 1)
    free = face[at[:, 1], at[:, 0]] < 0
    give(at[free, 1], at[free, 0], missing[free])
    for _ in range(rings):
        before, some = face.copy(), np.full(face.shape, -1)
        for y, x in ((1, 1), (1, -1), (-1, 1), (-1, -1), (0, 1), (0, -1), (1, 0), (-1, 0)):
            beside = np.roll(before, (y, x), (0, 1))
            some = np.where(beside >= 0, beside, some)
        y, x = np.nonzero((before < 0) & (some >= 0))
        give(y, x, some[y, x])
    return face, share


class Skin:
    def __init__(self, shape, flat, size):
        its, lie = np.load(shape), np.load(flat)
        self.size = size
        self.triangles, self.which, self.corners = its["triangles"], lie["which"], lie["corners"]
        uv = lie["uv"]
        face, share = drawn(uv[self.corners] * size, size)
        self.known = face >= 0
        self.own, s = face[self.known], share[self.known]
        self.share = np.concatenate([1.0 - s.sum(1, keepdims=True), s], 1)
        self.its = {name: its[name] for name in its.files}
        places, base = its["places"], its["base"]
        self.normals_base = normals_of(base, self.triangles)
        self.normals_rest = normals_of(its["rest"], self.triangles)
        normals = normals_of(places, self.triangles)
        self.normals, self.tangents = normals, tangents(places[self.which], normals[self.which], uv, self.corners)
        # How the surface runs on from pixel to pixel.
        tri, flat_ = base[self.triangles], uv[self.corners] * size
        e1, e2, d1, d2 = tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0], flat_[:, 1] - flat_[:, 0], flat_[:, 2] - flat_[:, 0]
        whole = d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]
        whole = np.where(np.abs(whole) < 1e-9, 1e-9, whole)[:, None]
        self.right, self.down = (e1 * d2[:, 1:] - e2 * d1[:, 1:]) / whole, (e2 * d1[:, :1] - e1 * d2[:, :1]) / whole
        self.fine = 1000.0 * np.sqrt(np.linalg.norm(np.cross(self.right, self.down), axis=1))
        self.arm = Arm()
        mesh_rest = its["whole_rest"]
        self.relief = Relief(self.arm, mesh_rest, its["whole_triangles"])
        print(f"{self.known.mean() * 100:.0f} % of the pictures are skin; pixels are {np.quantile(self.fine[self.own], [0.1, 0.5, 0.9]).round(3).tolist()} mm wide")

    def of(self, values, rows):
        return np.einsum("nk,nk...->n...", self.share[rows], values[self.triangles[self.own[rows]]])

    def round_(self, places, normals, rows):
        """Places at rest between the corners, on the smooth surface instead of on flat triangles."""
        faces, much = self.triangles[self.own[rows]], self.share[rows]
        flat = np.einsum("nk,nkx->nx", much, places[faces])
        result = np.zeros_like(flat)
        for it in range(3):
            n, p = normals[faces[:, it]], places[faces[:, it]]
            result += much[:, it, None] * (flat - ((flat - p) * n).sum(1, keepdims=True) * n)
        return 0.3 * flat + 0.7 * result

    def painted(self, tones):
        """Works all pixels out, some of them at a time."""
        count = len(self.own)
        self.high, self.colour, self.rough = np.zeros(count), np.zeros((count, 3)), np.zeros(count)
        its, relief = self.its, self.relief
        for begin in range(0, count, 240000):
            rows = slice(begin, begin + 240000)
            places, follows = self.round_(its["rest"], self.normals_rest, rows), self.of(its["follows"], rows)
            normals = unit(self.of(self.normals_rest, rows))
            fine = self.fine[self.own[rows]]
            low = relief.large(places, normals, follows)
            high, dark = relief.small(places, normals, follows, fine)
            self.high[rows] = low + high
            pressed = self.of(its["pressed"], rows) * 1000.0
            self.colour[rows], self.rough[rows] = self.tinted(tones, places * 1000.0, normals, follows, high, dark, pressed, fine)
            print(f"   {min(begin + 240000, count) * 100 // count} %", flush=True)

    def tinted(self, tones, places, normals, follows, high, dark, pressed, fine):
        """The colour of the skin and how rough it is. What is said of colours here is how much of red,
        green and blue comes back."""
        relief, of = self.relief, self.relief.of
        inner, nail = relief.palmar(places, normals, follows), relief.on_nails(places, normals, follows)
        y = places[:, 1]
        # The back of the hand, a little lighter arm, and the palm.
        hand = smooth(-20.0, 10.0, y)[:, None]
        under = smooth(-0.2, 0.7, normals[:, 2]) * smooth(12.0, -12.0, y)
        colour = (1.0 - hand) * tones[0] + hand * tones[1]
        colour = colour * (1.0 + under[:, None] * SOFT(0.13, 0.17, 0.20))
        palm = tones[1] * SOFT(1.50, 1.73, 1.98)
        colour = colour + inner[:, None] * (palm - colour)
        # Blood shines through where skin is thin or busy: tips, knuckles, the balls of the hand.
        tips, knuckles = np.zeros(len(places)), np.zeros(len(places))
        for finger in FINGERS:
            flat = relief.local(finger + "3", places)
            end = NAILS[finger][3]
            tips += of(follows, finger + "3") * smooth(0.25 * end, 0.85 * end, flat[:, 1])
            for joint in (2, 3):
                flat = relief.local(f"{finger}{joint}", places)
                out = np.clip(normals @ relief.frames[f"{finger}{joint}"][1][:, 2], 0.0, 1.0)
                wide = (7.5 if joint == 3 else 9.0) if finger == "thumb" else 5.0
                knuckles += bell(flat[:, 1], wide) * out**0.7 * of(follows, f"{finger}{joint - 1}", f"{finger}{joint}")
        patch = 0.75 + 0.5 * noise(places / 6.0, 401)
        colour *= 1.0 + (np.minimum(knuckles, 1.0) * patch)[:, None] * SOFT(-0.13, -0.24, -0.25)
        colour *= 1.0 + (np.minimum(tips, 1.0) * patch * (0.35 + 0.65 * inner))[:, None] * SOFT(0.03, -0.13, -0.13)
        ball = inner * np.maximum(bell(np.hypot((places[:, 0] - 30.0) / 13.0, (y - 34.0) / 18.0), 1.0), bell(np.hypot((places[:, 0] + 25.0) / 9.0, (y - 32.0) / 18.0), 1.0))
        colour *= 1.0 + ball[:, None] * SOFT(0.02, -0.07, -0.06)
        # No skin is of one colour.
        for wide, much, seed in ((26.0, 0.10, 410), (8.0, 0.09, 420), (2.6, 0.07, 430)):
            it = cloudy(places / wide, seed, 2)
            colour *= 1.0 + much * it[:, None] * SOFT(0.65, 1.0, 1.1)
        red = cloudy(places / 11.0, 440, 2)
        colour *= 1.0 + red[:, None] * SOFT(0.035, -0.045, -0.035)
        grain = noise(places / 0.42, 450) - 0.5
        colour *= 1.0 + 0.075 * grain[:, None]
        # Palms have small pale and red spots side by side.
        spots = cloudy(places / 1.7, 460, 2)
        colour *= 1.0 + (0.07 * inner * spots)[:, None] * SOFT(0.35, 1.0, 1.0)
        # Creases are darker, furrows a little.
        colour *= 1.0 + dark[:, None] * SOFT(-0.26, -0.42, -0.46)
        colour *= 1.0 + np.clip(high * 1.1, -0.11, 0.05)[:, None] * SOFT(0.8, 1.1, 1.15)
        # Veins under the skin of the arm look blue and green.
        blue = np.zeros(len(places))
        for line, _, wide in relief.veins:
            far, along = to_line(places, line)
            blue = np.maximum(blue, bell(far, 1.25 * wide) * smooth(0.0, 0.1, along) * smooth(1.0, 0.8, along))
        blue *= (1.0 - 0.8 * inner) * (0.55 + 0.45 * noise(places / 9.0, 470))
        colour *= 1.0 + blue[:, None] * SOFT(-0.13, -0.050, -0.01)
        # A few small birthmarks, and hairs on the outside of the arm.
        for at in ((-17.0, -31.0), (21.0, -58.0)):
            far = np.linalg.norm(places[:, :2] - at, axis=1) + 0.25 * cloudy(places / 0.8, 480, 1)
            colour *= 1.0 - (smooth(0.85, 0.45, far) * (normals[:, 2] > 0.0))[:, None] * SOFT(0.42, 0.52, 0.55)
        # Where the phone presses, blood goes away to the sides.
        press = smooth(0.15, 0.9, pressed) * inner
        colour *= 1.0 + press[:, None] * SOFT(0.05, 0.12, 0.09)
        rough = 0.50 + 0.05 * inner - 0.05 * np.minimum(knuckles, 1.0) - 0.05 * np.minimum(tips, 1.0) * inner
        rough += 0.05 * cloudy(places / 3.0, 490, 2) + 0.10 * (noise(places / 0.35, 491) - 0.5) + 0.20 * dark
        self.nails(places, normals, follows, colour, rough, fine)
        return np.clip(colour, 0.0, 1.0), np.clip(rough, 0.05, 1.0)

    def nails(self, places, normals, follows, colour, rough, fine):
        """Nails show the blood below them: they are a little lighter than the skin around them and hardly redder.
        At their root is a paler half moon, in front a pale edge. No line is drawn narrower than the pixels are
        wide, or it would come out as a row of stitches."""
        relief = self.relief
        skin = colour.copy()
        for index, finger in enumerate(FINGERS):
            some = np.flatnonzero((relief.of(follows, finger + "3") > 0.5) & (normals @ relief.frames[finger + "3"][1][:, 2] > -0.1))
            rim, front, u, v, flat = relief.nail(finger, places[some])
            wide = 0.75 * fine[some]
            line_ = lambda far, own: bell(far, np.hypot(own, wide)) * own / np.hypot(own, wide)
            step = lambda far, own: smooth(np.maximum(own, wide), -np.maximum(own, wide), far)
            on = step(rim + 0.02, 0.10)
            around = np.median(skin[some], 0)
            bed = around * SOFT(1.24, 1.22, 1.26) * (1.0 + 0.05 * cloudy(places[some] / 3.0, 500 + index, 2)[:, None])
            bed = bed * (1.0 - 0.10 * smooth(0.55, 0.95, np.abs(u))[:, None] * SOFT(0.6, 1.0, 1.0))
            moon = smooth(0.06, -0.06, v - (0.27 if finger == "thumb" else 0.17) * (1.0 - 1.15 * u * u)) * (0.6 if finger == "thumb" else 0.4)
            bed = bed + moon[:, None] * (around * SOFT(1.50, 1.55, 1.65) - bed)
            # A redder band where the nail comes off its bed, and then the edge.
            line = -front - (0.75 if finger == "thumb" else 0.50) - 0.10 * cloudy(flat[:, :1].repeat(3, 1) / 2.6, 510 + index, 2) + 0.25 * u * u
            bed = bed * (1.0 + (bell(line - 0.35, 0.40) * 0.5)[:, None] * SOFT(-0.05, -0.18, -0.16))
            edge = step(line, 0.14)
            bed = bed + edge[:, None] * (around * SOFT(1.70, 2.40, 3.10) - bed)
            stripes = cloudy(np.stack([flat[:, 0] / 0.5, flat[:, 1] / 25.0, np.full(len(some), 3.0 * index)], 1), 520, 2)
            bed = bed * (1.0 + 0.030 * stripes)[:, None]
            own = skin[some]
            # The skin around it is dry and paler at the root, redder at the sides, dark in the gap.
            beside = smooth(0.5, -0.5, front)
            own = own * (1.0 + (bell(rim - 0.45, 0.28) * beside)[:, None] * (1.0 if finger == "thumb" else 0.4) * SOFT(0.10, 0.07, 0.05))
            own = own * (1.0 + (bell(rim - 1.7, 0.9) * beside)[:, None] * SOFT(-0.02, -0.12, -0.12))
            own = own * (1.0 - (line_(rim - 0.05, 0.13) * beside)[:, None] * SOFT(0.42, 0.55, 0.60))
            own = own * (1.0 - (line_(front - 0.25, 0.22) * smooth(1.1, 0.9, np.abs(u)))[:, None] * SOFT(0.35, 0.48, 0.52))
            colour[some] = own + on[:, None] * (bed - own)
            rough[some] += on * (0.40 + 0.04 * stripes + 0.08 * edge - rough[some])

    def filled(self, values):
        picture = np.zeros((*self.known.shape, values.shape[1]), np.float32)
        picture[self.known] = values
        return F.filled(picture, self.known, 8)

    def bumps(self):
        """The way each pixel really looks, as seen from the surface of the mesh there."""
        known, high = self.known, np.zeros(self.known.shape)
        high[known] = self.high
        inner = known.copy()
        for axis in (0, 1):
            for step in (-1, 1):
                inner &= np.roll(inner, step, axis)
        high = np.where(inner, blurred(self.filled(self.high[:, None])[..., 0].astype(float), 0.55), high) / 1000.0

        def slopes(axis):
            """From pixel to pixel, but never across the border of a piece: that would show as a line."""
            total, much = np.zeros(high.shape), np.zeros(high.shape)
            for step in (-1, 1):
                beside, there = np.roll(high, step, axis), np.roll(known, step, axis) & known
                total += np.where(there, (high - beside) * step, 0.0)
                much += there
            return (total / np.maximum(much, 1.0))[known]

        across, along = slopes(1), slopes(0)
        result = np.zeros((len(self.own), 3))
        for begin in range(0, len(self.own), 400000):
            rows = slice(begin, begin + 400000)
            face = self.own[rows]
            a, b = self.right[face], self.down[face]
            aa, bb, ab = (a * a).sum(1), (b * b).sum(1), (a * b).sum(1)
            whole = np.maximum(aa * bb - ab * ab, 1e-24)
            p, q = across[rows], along[rows]
            slope = ((bb * p - ab * q) / whole)[:, None] * a + ((aa * q - ab * p) / whole)[:, None] * b
            steep = np.linalg.norm(slope, axis=1, keepdims=True)
            slope *= np.minimum(1.0, 1.1 / np.maximum(steep, 1e-9))
            true = unit(unit(self.of(self.normals_base, rows)) - slope)
            much, corner = self.share[rows], self.corners[face]
            n = unit(np.einsum("nk,nkx->nx", much, self.normals[self.which[corner]]))
            t4 = np.einsum("nk,nkx->nx", much, self.tangents[corner])
            t = t4[:, :3]
            t = unit(t - n * (t * n).sum(1, keepdims=True))
            up = np.cross(n, t) * np.sign(t4[:, 3:])
            result[rows] = np.stack([(true * t).sum(1), (true * up).sum(1), (true * n).sum(1)], 1)
        result[:, 2] = np.maximum(result[:, 2], 0.15)
        return unit(result)


def store(path, pixels, quality):
    """A JPEG with all its colours at full size. Blender cannot write that, so another Python has to help."""
    pixels = np.clip(np.round(pixels), 0, 255).astype(np.uint8)
    high, wide = pixels.shape[:2]
    code = "import sys; from PIL import Image; d = sys.stdin.buffer.read(); Image.frombytes('RGB', (%d, %d), d).save(sys.argv[1], quality=%d, subsampling=0, optimize=True)" % (wide, high, quality)
    subprocess.run(["/usr/bin/python3", "-c", code, path], input=pixels.tobytes(), check=True)


def save(shape, flat, work, size):
    skin = Skin(shape, flat, size)
    tones = his_skin()
    print("his skin:", F.shown(tones).round().tolist())
    skin.painted(tones)
    known = skin.known
    colour = skin.filled(skin.colour)
    store(os.path.join(work, "colour.jpg"), F.shown(colour), 93)
    bumps = skin.filled(skin.bumps())
    bumps = bumps / np.maximum(np.linalg.norm(bumps, axis=2, keepdims=True), 1e-9)
    store(os.path.join(work, "bumps.jpg"), 127.5 + 127.5 * bumps, 93)
    rough = skin.filled(skin.rough[:, None])[..., 0]
    store(os.path.join(work, "rough.jpg"), np.stack([np.full_like(rough, 255.0), 255.0 * rough, np.zeros_like(rough)], 2), 88)
    print("pictures:", {it: f"{os.path.getsize(os.path.join(work, it)) / 1e6:.2f} MB" for it in ("colour.jpg", "bumps.jpg", "rough.jpg")}, f"{known.mean():.2f} filled")
