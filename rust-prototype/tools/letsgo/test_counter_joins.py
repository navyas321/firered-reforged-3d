"""A counter whose Let's Go part does not join into one bar is made by rule (pictures 135, 137, 192, 213: hollow frames, curved segments, separate desks).
usage: python -m pytest test_counter_joins.py"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402
import room_cover  # noqa: E402

TONE = (0.5, 0.4, 0.3, 1.0)
BOX = [((-0.4, 0.0, -0.45), (0.4, 0.65, 0.45))]
# a showcase whose top does not draw: a front and a back rail
HOLLOW = [((-0.4, 0.0, 0.35), (0.4, 0.65, 0.45)), ((-0.4, 0.0, -0.45), (0.4, 0.65, -0.35))]


def piece(tmp_path, name, boxes):
    rooms._made_parts(str(tmp_path / name), [("body", TONE, boxes)])
    return "letsgo/rooms/" + name


def entry(path, run, size, **more):
    art = dict(path=path, size=list(size), y=[0.0, 0.65], want=[6.92, 0.92], counted=[1.0, 1.0], worst=1.0, run=dict(path=run, size=[0.8, 0.65, 0.92]), **more)
    return dict(pieces=dict(counter=art))


def joins(tmp_path, path):
    return room_cover.bar_joins(str(tmp_path / os.path.basename(path)))


def test_a_box_joins_and_a_hollow_frame_does_not(tmp_path):
    assert joins(tmp_path, piece(tmp_path, "box.glb", BOX))
    assert not joins(tmp_path, piece(tmp_path, "hollow.glb", HOLLOW))


def test_the_department_stores_counter_of_two_rails_is_made_by_rule(tmp_path):
    """CeladonCity_DepartmentStore_1F, FireRed's counter cells (3..9, 8) and round: the bar laid as copies is a hollow frame."""
    run = piece(tmp_path, "c_run.glb", HOLLOW)
    e = entry(run, run, (0.8, 0.65, 0.92), repeat=True)
    assert rooms.counter_in_one_bar("CeladonCity_DepartmentStore_1F", e, str(tmp_path), lambda s: None)
    art = e["pieces"]["counter"]
    assert art["path"] == art["run"]["path"] and art["size"] == art["run"]["size"] and art["repeat"]
    assert joins(tmp_path, art["path"])
    # whole pieces only along a run (FireRed's cells less 0.08): half a cell long, so no end of the counter stays open
    assert art["size"][0] == rooms.MADE_BAR_LONG <= 0.46


def test_copies_that_leave_gaps_are_laid_as_the_bar_that_joins(tmp_path):
    """Route 12's gate: copies of the whole part stand as separate desks; the bar cut from its middle is one."""
    whole = piece(tmp_path, "g.glb", [((-0.78, 0.0, -0.3), (-0.5, 0.65, 0.3)), ((0.5, 0.0, -0.3), (0.78, 0.65, 0.3))])
    run = piece(tmp_path, "g_run.glb", BOX)
    e = entry(whole, run, (1.56, 0.65, 0.6), repeat=True)
    assert rooms.counter_in_one_bar("Route12_NorthEntrance_1F", e, str(tmp_path), lambda s: None)
    assert e["pieces"]["counter"]["path"] == run and e["pieces"]["counter"]["size"] == [0.8, 0.65, 0.92]
    assert not (tmp_path / "g.glb").exists()


def test_a_counter_that_joins_and_a_whole_one_keep_their_part(tmp_path):
    box = piece(tmp_path, "m.glb", BOX)
    run = piece(tmp_path, "m_run.glb", BOX)
    for more in (dict(repeat=True), dict(whole=True)):
        e = entry(box, run, (0.8, 0.65, 0.92), **more)
        assert not rooms.counter_in_one_bar("PewterCity_Museum_1F", e, str(tmp_path), lambda s: None)
        assert e["pieces"]["counter"]["path"] == box
    # a whole piece is drawn once over its group: only its bar (the corners and the cells beside it) is made again
    u = piece(tmp_path, "u.glb", HOLLOW)
    hollow_run = piece(tmp_path, "u_run.glb", HOLLOW)
    e = entry(u, hollow_run, (5.0, 0.65, 2.6), whole=True)
    assert rooms.counter_in_one_bar("SilphCo_7F", e, str(tmp_path), lambda s: None)
    assert e["pieces"]["counter"]["path"] == u and joins(tmp_path, hollow_run)
