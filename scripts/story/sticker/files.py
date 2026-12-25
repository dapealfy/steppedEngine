"""Reading and writing the pictures: PNG by hand, because only numpy is needed that way, and JPEG with `sips` of macOS."""

import struct
import subprocess
import tempfile
import zlib

import numpy as np


def write_png(path, picture):
    """Writes numbers from 0 to 1 as an RGBA file, each row with the filter that makes it smallest."""
    pixels = (np.clip(picture, 0, 1) * 255 + 0.5).astype(np.uint8)
    height, width, channels = pixels.shape
    raw = pixels.reshape(height, -1).astype(np.int16)
    left = np.pad(raw, ((0, 0), (channels, 0)))[:, :-channels]
    up = np.pad(raw, ((1, 0), (0, 0)))[:-1]
    corner = np.pad(up, ((0, 0), (channels, 0)))[:, :-channels]
    guess = left + up - corner
    a, b, c = abs(guess - left), abs(guess - up), abs(guess - corner)
    paeth = np.where((a <= b) & (a <= c), left, np.where(b <= c, up, corner))
    tries = [raw, raw - left, raw - up, raw - (left + up) // 2, raw - paeth]
    tries = [it.astype(np.uint8) for it in tries]
    cost = np.stack([np.abs(it.astype(np.int8).astype(np.int32)).sum(1) for it in tries])
    best = cost.argmin(0)
    rows = np.empty((height, raw.shape[1] + 1), np.uint8)
    rows[:, 0] = best
    for kind, it in enumerate(tries):
        rows[best == kind, 1:] = it[best == kind]

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    head = struct.pack(">IIBBBBB", width, height, 8, 6 if channels == 4 else 2, 0, 0, 0)
    with open(path, "wb") as file:
        file.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"sRGB", b"\0"))
        file.write(chunk(b"IDAT", zlib.compress(rows.tobytes(), 9)) + chunk(b"IEND", b""))


def read_png(path):
    """Reads a file that write_png has written, as numbers from 0 to 1."""
    data = open(path, "rb").read()
    at, packed = 8, b""
    while at < len(data):
        size, name = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + size]
        if name == b"IHDR":
            width, height, _, kind = struct.unpack(">IIBB", body[:10])
        elif name == b"IDAT":
            packed += body
        at += size + 12
    channels = 4 if kind == 6 else 3
    rows = np.frombuffer(zlib.decompress(packed), np.uint8).reshape(height, -1)
    pixels = np.zeros((height + 1, width + 1, channels), np.uint8)
    for y in range(height):
        kind, line, up = rows[y, 0], rows[y, 1:].reshape(width, channels), pixels[y]
        now = pixels[y + 1]
        if kind == 0:
            now[1:] = line
        elif kind == 1:
            now[1:] = np.cumsum(line, 0, dtype=np.uint8)
        elif kind == 2:
            now[1:] = line + up[1:]
        else:
            unfilter(kind, line, up, now)
    return pixels[1:, 1:].astype(np.float32) / 255


def unfilter(kind, line, up, now):
    """The two filters of PNG in which every pixel needs the one before it."""
    a = [0] * line.shape[1]
    for x, (it, b, c) in enumerate(zip(line.tolist(), up[1:].tolist(), up[:-1].tolist())):
        if kind == 3:
            a = [(i + (j + k) // 2) & 255 for i, j, k in zip(it, a, b)]
        else:
            best = []
            for i, j, k, l in zip(it, a, b, c):
                p, q, r = abs(k - l), abs(j - l), abs(j + k - 2 * l)
                best.append((i + (j if p <= q and p <= r else k if q <= r else l)) & 255)
            a = best
        now[x + 1] = a


def write_jpg(path, picture):
    with tempfile.TemporaryDirectory() as folder:
        write_png(f"{folder}/it.png", picture)
        options = ["-s", "format", "jpeg", "-s", "formatOptions", "90"]
        subprocess.run(["sips", *options, f"{folder}/it.png", "--out", str(path)], check=True, capture_output=True)
