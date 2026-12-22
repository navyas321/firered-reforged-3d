"""D-1397 (R15): a standing thing of FireRed's on a cell one walks on is drawn at that cell's back edge, a quarter of the cell deep at most, whole in height, so
RED never stands inside it. The footprint is two rows; the thing stands in the lower row's first quarter."""
import pytest

import import_letsgo_rooms as R


@pytest.mark.parametrize("how", ["orb_lamp", "glass_screen", "flower_vase"])
def test_a_standing_thing_on_a_walked_cell_keeps_to_its_back_edge(monkeypatch, tmp_path, how):
    made = []
    monkeypatch.setattr(R, "_made_parts", lambda out, parts: made.extend(parts))
    R.MAKERS[how](str(tmp_path / "x.glb"), 2.0, 2.0)
    tall = 0.0
    for _, _, shapes in made:
        for shape in shapes:
            if shape[0] == "disc":
                _, _, cy, cz, radius, depth, _ = shape
                z0, z1, top = cz - depth / 2, cz + depth / 2, cy + radius
            else:
                (_, _, z0), (_, top, z1) = shape
            assert -1e-6 <= z0 and z1 <= 0.25 + 1e-6, shape
            tall = max(tall, top)
    assert tall >= 0.8, "whole in height"
