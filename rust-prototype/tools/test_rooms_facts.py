"""Tests for rooms_facts.py and letsgo/interiors_census.py on made-up inputs. Run: python -I tools/test_rooms_facts.py"""
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE / "letsgo"))
import rooms_facts as r
import interiors_census as c


def test_names_from_an_importer():
    text = "X = 1\nNAMES = {\n    'PalletTown': 'pallet', 'Route1': 'route1',\n    'PalletTown_PlayersHouse_1F': 'home',\n}\nY = {'Other': 1}\n"
    assert r.names_in(text) == ["PalletTown", "Route1", "PalletTown_PlayersHouse_1F"]


def test_cells_split_primary_and_secondary_and_read_collision():
    primary = (0, 0x83)          # id 1 is a PC
    secondary = (0, 0x81)        # secondary id 1 (0x281) is a bookshelf
    words = [1, 0x281, (1 << 10) | 0, 0]
    cs = r.cells(words, primary, secondary, "P", "S")
    assert cs == [("P", 1, 0x83, 0), ("S", 0x281, 0x81, 0), ("P", 0, 0, 1), ("P", 0, 0, 0)]
    assert [r.is_fixture(x) for x in cs] == [True, True, True, False], "a wall counts, a plain floor does not"


def test_labels_and_behaviours():
    labels = r.metatile_labels("#define METATILE_Building_PCOff  0x062\n#define METATILE_GenericBuilding1_PlayersPCOn 0x28A\n")
    assert labels == {("gTileset_Building", 0x62): "PCOff", ("gTileset_GenericBuilding1", 0x28A): "PlayersPCOn"}
    assert r.behaviour_names("#define MB_NORMAL 0x00\n#define MB_PC 0x83\n") == {0: "MB_NORMAL", 0x83: "MB_PC"}


def test_attribute_paths():
    headers = "const struct Tileset gTileset_Lab =\n{\n    .metatiles = gMetatiles_Lab,\n    .metatileAttributes = gMetatileAttributes_Lab,\n};\n"
    metatiles = 'const u32 gMetatileAttributes_Lab[] = INCBIN_U32("data/tilesets/secondary/lab/metatile_attributes.bin");\n'
    assert r.attribute_paths(headers, metatiles) == {"gTileset_Lab": "data/tilesets/secondary/lab/metatile_attributes.bin"}


def test_interior_pieces_by_kind():
    assert c.piece_model("bm_chair02_1") == "bm_chair02" and c.piece_model("bm_tv011") == "bm_tv011"
    assert c.piece_kind("bm_chair02") == "chair" and c.piece_kind("bm_tv011") == "tv"
    assert [c.room_kind(f) for f in ["t001r01", "t002pc01", "t003gym", "r002g01", "area01", "test_chr01"]] == \
        ["r", "pc", "gym", "g", None, None]
    rooms = {("t001r01", "t001r0101_00"): ["t001r0101_00", "bm_chair02_1", "bm_chair02_2", "bm_tv011", "floor"],
             ("t002pc01", "t002pc01_00"): ["bm_chair03"]}
    pieces, models, where = c.census(rooms)
    assert pieces == {"chair": 3, "tv": 1}
    assert models["chair"] == {"bm_chair02", "bm_chair03"} and where["chair"] == {"t001r01", "t002pc01"}


if __name__ == "__main__":
    for name, f in list(globals().items()):
        if name.startswith("test_"):
            f()
            print("ok", name)
