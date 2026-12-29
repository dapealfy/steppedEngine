#!/usr/bin/env python3
"""Takes the songs for remix.py apart, into the voice and all the rest, and makes them as fast as the set, with a beat at
the first sample.

    python3 scripts/club/vocals.py MODEL STEMS NAME=BEATS ...

    python3 scripts/club/vocals.py Kim_Vocal_2.onnx target/stems mise=126.01 tune=127.99 happy=124.02 good=115.0

MODEL is Kim_Vocal_2.onnx, which Ultimate Vocal Remover uses, NAME one of FILES, and BEATS about how many beats a minute
the song has: it has to keep them from its beginning to its end. A song takes about two minutes. It needs numpy,
onnxruntime, ffmpeg and rubberband."""

import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

import remix

RATE = remix.RATE
SONGS = Path(__file__).resolve().parents[2] / "assets/radio/songs"
FILES = {
    "mise": "mise-alive-doing-it-right",
    "tune": "kellee-maize-j-glaze-productions-in-tune-j-glaze-remix",
    "happy": "lamprey-happy",
    "good": "benjimanji-good-feeling",
}
# How the model wants to see a sound: pieces of so many samples, so far apart, their lowest rows, and so many at once.
SIZE, HOP, ROWS, COUNT = 7680, 1024, 3072, 256


def read(file):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(file), "-ac", "2", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True)
    return np.frombuffer(raw.stdout, np.float32).reshape(-1, 2).T


def voice_of(sound, model):
    window = np.hanning(SIZE + 1)[:SIZE].astype(np.float32)
    whole, edge = HOP * (COUNT - 1), SIZE // 2
    step, length = whole - 2 * edge, sound.shape[1]
    more = step - length % step
    padded = np.pad(sound, ((0, 0), (edge, more + edge)))
    pieces = []
    for at in range(0, length + more, step):
        piece = np.pad(padded[:, at : at + whole], ((0, 0), (edge, edge)), "reflect")
        seen = np.fft.rfft(np.lib.stride_tricks.sliding_window_view(piece, SIZE, axis=1)[:, ::HOP] * window, axis=2)
        asked = np.stack([seen[0].real, seen[0].imag, seen[1].real, seen[1].imag])[:, :, :ROWS].transpose(0, 2, 1)[None].astype(np.float32)
        asked[:, :, :3] = 0
        told = model.run(None, {model.get_inputs()[0].name: asked})[0][0].transpose(0, 2, 1)
        heard = np.zeros((2, COUNT, SIZE // 2 + 1), np.complex64)
        heard[:, :, :ROWS] = told[0::2] + 1j * told[1::2]
        parts = np.fft.irfft(heard, SIZE, axis=2).astype(np.float32) * window
        out, weight = np.zeros((2, SIZE + HOP * (COUNT - 1)), np.float32), np.zeros(SIZE + HOP * (COUNT - 1), np.float32)
        for index in range(COUNT):
            out[:, index * HOP : index * HOP + SIZE] += parts[:, index]
            weight[index * HOP : index * HOP + SIZE] += window**2
        pieces.append((out / np.maximum(weight, 1e-6))[:, 2 * edge : 2 * edge + step])
    return np.concatenate(pieces, 1)[:, :length]


def beats_of(sound, about):
    """How many beats a minute it has exactly, and when the first one is, in seconds."""
    mono, hop = sound.mean(0)[::2], 256
    seen = np.lib.stride_tricks.sliding_window_view(np.pad(mono, 512), 1024)[::hop] * np.hanning(1024)
    loud = np.log1p(100 * np.abs(np.fft.rfft(seen, axis=1)))
    begins = np.maximum(np.diff(loud, axis=0, prepend=loud[:1]), 0).mean(1)
    begins, when = begins - begins.mean(), np.arange(len(begins)) * hop * 2 / RATE
    turn = lambda beats: (np.exp(-2j * np.pi * beats / 60 * when) * begins).sum()
    beats = max(np.arange(about - 0.15, about + 0.15, 0.002), key=lambda it: abs(turn(it)))
    return beats, (-np.angle(turn(beats)) / (2 * np.pi) * 60 / beats) % (60 / beats)


def stretched(sound, times):
    with tempfile.TemporaryDirectory() as folder:
        a, b = Path(folder) / "a.wav", Path(folder) / "b.wav"
        subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-c:a", "pcm_f32le", str(a)], input=sound.T.astype("<f4").tobytes(), check=True)
        subprocess.run(["rubberband", "-q", "--fine", "--time", f"{times:.8f}", str(a), str(b)], check=True)
        return read(b)


def main():
    import onnxruntime

    model = onnxruntime.InferenceSession(sys.argv[1], providers=["CPUExecutionProvider"])
    to = Path(sys.argv[2])
    to.mkdir(parents=True, exist_ok=True)
    for name, about in (it.split("=") for it in sys.argv[3:]):
        sound = read(SONGS / f"{FILES[name]}.mp3")
        beats, first = beats_of(sound, float(about))
        times = beats / (60 * RATE / remix.BEAT)
        voice = voice_of(sound, model)
        for what, part in (("voice", voice), ("rest", sound - voice)):
            np.save(to / f"{name}-{what}.npy", stretched(part, times)[:, round(first * times * RATE) % remix.BEAT :].astype(np.float32))
        print(f"{name}: {beats:.2f} beats a minute, {times:.4f} times as long", flush=True)


if __name__ == "__main__":
    main()
