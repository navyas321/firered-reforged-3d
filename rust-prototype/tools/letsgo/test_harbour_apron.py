"""card sea-past-the-edge: Vermilion's sea ended in a straight line past the harbour: the import's own sea side is carried on to the horizon. A made-up sheet."""
from unittest import mock

import import_letsgo_field as field


def test_the_sides_the_import_draws_are_carried_on_and_no_other(tmp_path):
    def write(path, sea_path, sides):
        assert (sea_path, sides) == ("sea.glb", ["down"])
        open(path, "wb").write(b"glb")
        return dict(meshes=1)
    with mock.patch.object(field.wet_rules, "write_sea_apron", write):
        got = field.harbour_apron(str(tmp_path), "vermilion", "sea.glb", field.SHIPS["vermilion"]["sea_edges"])
        assert [s["path"] for s in got] == ["letsgo/vermilion_seafar.glb"]
        assert field.harbour_apron(str(tmp_path), "ssanne_exterior", "sea.glb", []) == []
