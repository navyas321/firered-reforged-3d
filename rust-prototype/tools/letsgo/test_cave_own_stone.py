"""card rock-tunnel-torn-walls (the grey box at (45,27)): a bare blocked cell in a cave takes the cave's own stone, not a plain box. Made-up fills."""
import import_letsgo_field as field


def fill(cell, model, kind="rock", drawn=True, **more):
    return dict(dict(cell=list(cell), kind=kind, drawn=drawn, scale=0.9, source=dict(model=model, parts=[[1, 2]])), **more)


def test_the_stone_is_a_whole_rock_the_caves_own_model_stands_on_a_cell():
    key = ("own", ((1, 2),), False, False, 0)
    fills = [fill((0, 0), "route"), fill((1, 0), "own", kind="tree"), fill((2, 0), "own", mound=True), fill((3, 0), "own", drawn=False), fill((4, 0), "own")]
    assert field.own_stone(fills, {"own"}, {key: "stone.glb", ("route", ((1, 2),), False, False, 0): "grass.glb"}) == ("stone.glb", 0.9, 1.0)
    assert field.own_stone(fills[:4], {"own"}, {key: "stone.glb"}) is None, "no whole stone of its own: the box stays"
