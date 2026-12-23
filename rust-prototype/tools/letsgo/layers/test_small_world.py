import os

import small_world

KEPT = os.path.join(small_world.DATA, "..", "tests", "fixtures", "made-world")


def _files(folder):
    out = {}
    for base, _, names in os.walk(folder):
        for name in names:
            with open(os.path.join(base, name), encoding="utf-8") as f:
                out[os.path.relpath(os.path.join(base, name), folder).replace(os.sep, "/")] = f.read()
    return out


def test_the_kept_small_world_is_what_the_script_writes(tmp_path):
    small_world.make(str(tmp_path))
    assert _files(str(tmp_path)) == _files(KEPT)


def test_the_small_world_places_every_event(tmp_path):
    report = small_world.make(str(tmp_path))
    for zone in small_world.SIX:
        line = next(line for line in report.splitlines() if "(%s):" % zone in line)
        assert "0 unplaced, 0 faults" in line, line
