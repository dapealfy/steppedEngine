"""The sheet that every layer of the logo is drawn on, and where the letters lie on it."""

import numpy as np

from . import letters

WIDTH, HEIGHT = 2400, 1000
WORD = 1600                 # how wide the seven letters are: the sky reaches a quarter of that further on both sides
MIDDLE = 0.53               # what lies in the middle of the sheet, in heights of the letters below their upper edge


class Sheet:
    """`scale` makes everything smaller, for a quick look."""

    def __init__(self, scale=1.0):
        self.width, self.height = round(WIDTH * scale), round(HEIGHT * scale)
        self.placed, self.wide = letters.word()
        self.cap = WORD * scale / self.wide
        self.left = (self.width - self.wide * self.cap) / 2
        self.top = self.height / 2 - MIDDLE * self.cap
        # Where the middle of every column and row is, measured in the height of the letters.
        self.x = ((np.arange(self.width) + 0.5 - self.left) / self.cap).astype(np.float32)
        self.y = ((np.arange(self.height) + 0.5 - self.top) / self.cap).astype(np.float32)

    def pixels(self, points):
        return np.asarray(points, float) * self.cap + (self.left, self.top)

    def grid(self):
        return np.meshgrid(self.x, self.y)
