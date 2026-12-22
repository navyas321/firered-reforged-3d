"""The four lifts: Let's Go has no lift room like FireRed's, so their floor and walls are FireRed's own colours, never another building's pictures."""
import json
import os

from PIL import Image

import import_letsgo_rooms as R


def test_a_lifts_floor_and_walls_are_firereds_colours(tmp_path):
    (tmp_path / "tile-colours.json").write_text(json.dumps({"a|b": {"1": [1.0, 0.5, 0.0], "2": [0.5, 0.5, 1.0]}}), encoding="utf-8")
    # wall (blocked) over two rows of floor
    fr = dict(tiles=["...", "...", "..."], tilesets=["a", "b"], cells=[2 | 1 << 10] * 3 + [1] * 6)
    entry, copies = {"floor": {"texture": "letsgo/rooms/donor.png"}, "wall": {"texture": "letsgo/rooms/donor.png", "trim": [1]}}, []
    R.lift_surfaces(entry, str(tmp_path), fr, [], str(tmp_path / "tex"), str(tmp_path / "out"), copies)
    for part, rgb in (("floor", (255, 128, 0)), ("wall", (128, 128, 255))):
        made = next(src for src, dst, *_ in copies if dst.endswith(os.path.basename(entry[part]["texture"])))
        assert Image.open(made).getpixel((0, 0)) == rgb, part
    assert "trim" not in entry["wall"] and entry["wall"]["cells"] == 1.0
