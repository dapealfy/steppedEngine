"""Makes what actors do in films, for the player's bones and for those of the crowd:

    python3 scripts/character/acts/make.py [ACT ...]

Recordings of real people and clips from Tripo come first; what nobody has recorded is set
by hand on top of them. Writes assets/people/acts/rafael.glb and crowd.glb, which
`cargo run --release --bin prepare-assets -- acts` packs."""

import sys

import crowd_acts
import crowd_chapter  # noqa: F401
import crowd_pier  # noqa: F401
import rafael_acts
import rafael_chapter  # noqa: F401
import rafael_night  # noqa: F401
import rigs
from shelf import write


def main():
    chosen = sys.argv[1:]
    for rig, acts in ((rigs.rafael(), rafael_acts.ACTS), (rigs.crowd(), crowd_acts.ACTS)):
        done = []
        for name, make in acts.items():
            if not chosen or name in chosen:
                act = make(rig)
                act.name = name
                done.append(act)
                print(f"{rig.name:7} {name:10} {act.body.count / 60:5.1f} s{' in a circle' if act.circle else ''}", flush=True)
        if chosen:
            continue
        out = rigs.ROOT / "assets" / "people" / "acts" / f"{rig.name}.glb"
        size = write(out, rig, done)
        print(f"{len(done)} acts, {sum(it.body.count for it in done) / 60:.0f} s, in {out} ({size / 1e6:.1f} MB)")


if __name__ == "__main__":
    main()
