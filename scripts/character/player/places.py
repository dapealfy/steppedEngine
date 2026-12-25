"""Where everything lies: the project, and the folder in which the steps hand each other what they
have worked out."""

import os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
if not os.environ.get("PLAYER_WORK"):
    raise SystemExit("PLAYER_WORK has to name the work folder, see make.py")
WORK = os.path.abspath(os.environ["PLAYER_WORK"])
# Which of his two shirts is made: `charcoal`, which has no sleeves, or `blue`, which Pak Gede gives him.
# For the blue one FIRST is the folder in which he has the other one on.
SHIRT = os.environ.get("PLAYER_SHIRT", "charcoal")
FIRST = os.path.abspath(os.environ.get("PLAYER_FIRST", WORK))
