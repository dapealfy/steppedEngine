"""Where everything lies: the project, and the folder in which the steps hand each other what they
have worked out."""

import os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
if not os.environ.get("PLAYER_WORK"):
    raise SystemExit("PLAYER_WORK has to name the work folder, see make.py")
WORK = os.path.abspath(os.environ["PLAYER_WORK"])
# Which of his two shirts is made: `charcoal`, which has no sleeves, or `blue`, which Pak Gede gives him. With
# `none` he gets no clothes at all, and no skin is left out: that is the body below what he buys, see ../wardrobe.
# For the other two FIRST is the folder in which he has the first one on.
SHIRT = os.environ.get("PLAYER_SHIRT", "charcoal")
# Which body he has: `tripo`, the first one, which came with its arms down, or `meshy`, which the user made from
# a picture of him in a T-pose.
BODY = os.environ.get("PLAYER_BODY", "tripo")
# How much stronger he is than the user's model came: 0 as he came, and 1 as muscles.py has it and as he is in the game.
# Only for `meshy`.
BULK = float(os.environ.get("PLAYER_BULK", 1.0))
# Which clothes he gets: the folder in assets/downloads that has player-shirt.glb, player-shorts.glb and
# player-shoe.glb. Those from `tripo` are painted in one colour each; all others keep their own colours.
CLOTHES = os.environ.get("PLAYER_CLOTHES", "tripo")
FIRST = os.path.abspath(os.environ.get("PLAYER_FIRST", WORK))
