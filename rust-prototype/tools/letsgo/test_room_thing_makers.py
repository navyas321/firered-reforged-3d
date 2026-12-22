"""room-thing-makers: the kinds that fell back to a plain block in the rooms have a shape of their own, in their cells."""
import import_letsgo_rooms as rooms

KINDS = (("plant", 1, 1), ("plant", 4, 2), ("shutter", 1, 0), ("shutter", 8, 0), ("binoculars", 2, 1), ("rubble", 1, 1), ("rubble", 3, 5),
         ("food", 1, 1), ("food", 4, 1), ("sign", 1, 1))


def test_each_kind_has_a_maker_that_is_not_the_block():
    for kind, _, _ in KINDS:
        how = rooms.made_how_for(kind)
        assert how == kind and how in rooms.COLOURED and rooms.MAKERS[how] is not rooms.block_piece, (kind, how)


def test_each_piece_stands_on_the_floor_in_its_cells(tmp_path):
    for kind, w, d in KINDS:
        size, ys = rooms.MAKERS[kind](str(tmp_path / "p.glb"), w, d, colour=(0.5, 0.4, 0.3))
        assert size[0] <= max(w, 1) + 0.05 and size[2] <= max(d, 1) + 0.05, (kind, w, d, size)
        assert abs(ys[0]) < 1e-6 and 0.3 <= ys[1] <= 2.01, (kind, ys)
