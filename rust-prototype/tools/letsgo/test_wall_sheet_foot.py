"""DESIGN-CENTERS-1222 card 2 (`wall-sheet-from-its-foot`): a wall picture laid as a sheet carries where the floor lies in it (`wall.foot`, the V from the
picture's bottom Let's Go's own wall wears at the floor), so the game's blocks wear the orange of a Center's wall and not the red panel at the sheet's foot.

No game files: made-up faces, and a made-up room run to the end of the rooms step."""
import os

import import_letsgo_rooms as R
import room_shell
from test_counter_bodies import NAME, made_room

H = 2.9 * R.UNIT


def north_wall(v_floor, v_top, low=0.0):
    """The two triangles of a north wall 10 cells long and 2.9 up, its picture's V running from `v_floor` at the floor to `v_top`."""
    pos = [(0.0, low, 0.0), (10 * R.UNIT, low, 0.0), (10 * R.UNIT, H, 0.0), (0.0, H, 0.0)]
    at = v_floor + (v_top - v_floor) * low / H
    uv = [(0.0, at), (1.0, at), (1.0, v_top), (0.0, v_top)]
    return [room_shell.Face("wall_t", 10 * R.UNIT * (H - low) / 2, low, H, "N", (0.0, 10 * R.UNIT), 0, False, f, {0: pos, 3: uv}, True) for f in ((0, 1, 2), (0, 2, 3))]


def test_the_foot_is_the_v_the_wall_wears_at_the_floor(monkeypatch):
    monkeypatch.setattr(R, "side_lengths", lambda model: {s: 10 * R.UNIT for s in "NSEW"})
    for faces, want in ((north_wall(0.52, 0.97), 0.52), (north_wall(1.52, 1.97), 0.52), (north_wall(0.52, 0.97, low=0.1 * R.UNIT), 0.52), (north_wall(0.0, 1.0), 0.0)):
        monkeypatch.setattr(R, "wall_faces", lambda model, texdir, faces=faces: faces)
        assert abs(R.wall_foot(None, "", "wall_t") - want) < 1e-3, want
    monkeypatch.setattr(R, "wall_faces", lambda model, texdir: north_wall(0.52, 0.97))
    assert R.wall_foot(None, "", "another") == 0.0, "no face wears it: no measure"


def test_a_made_up_rooms_sheet_wall_says_where_the_floor_lies_in_it(tmp_path, monkeypatch):
    (tmp_path / "wall_t.png").write_bytes(b"png")
    monkeypatch.setattr(R, "made_how", lambda data, name, kind: None)
    for name, value in (("wall_measure", ({"wall_t": 1.0}, {}, {}, {})), ("wall_by_colour", "wall_t"), ("wall_rows_of", 6.062), ("side_walls", {}),
                        ("wall_trim", []), ("frozen", True), ("tint_of", None), ("wall_tinted", None), ("wall_foot", 0.52)):
        monkeypatch.setattr(R, name, lambda *a, _v=value, **k: _v, raising=False)
    entry = made_room(tmp_path, monkeypatch, [], wall=("wall_t", 6.062, 1.0))
    assert entry["wall"]["once"] is True and entry["wall"]["foot"] == 0.52, entry["wall"]

