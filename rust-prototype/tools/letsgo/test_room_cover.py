"""0.17.2 "no invisible walls in rooms": a cell that blocks the player is never drawn as open floor.

The one test over the real import (needs the room import's rooms.json and its piece files; without them it is SKIPPED, and the skip
says why, pytest -rs): in every built room, every blocking cell is under a wall the room draws, the footprint of its piece, or a block
the import wrote for it (`fill`). The cells that are known and owned elsewhere are named in KNOWN: a test never skips one silently.
usage: python tools/letsgo/test_room_cover.py   (ROOMS_MANIFEST=<rooms.json> to name the import)
"""
import json
import os
import struct
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import game_data, room_cover  # noqa: E402

# (room, cell) -> why it stays as it is. Empty: every bare blocking cell of a built room is covered.
KNOWN = {}

# room -> why its way up is not whole / not full height. Named, never skipped silently: the import found no stairs part of that kind that reaches the
# height and stands whole, so it keeps the nearest one (the import says so in the room's `why`).
WAYS_KNOWN = {}

# The rooms whose telephone the import leaves out (RC-19: no Let's Go phone it may take fits all of FireRed's telephones of the room within
# the bound): their telephone cells show blocks. Named, never skipped silently. None now: Silph Co. 3F, 5F, 6F, 8F and 10F take 9F's phone
# on its table from their own building (RC-3b, BUG-cf3f1557); 2F, 4F, 7F and 11F (a telephone against the north wall one cell wide and two
# deep, beside the side walls' two wide and one deep) and the Rocket Warehouse (one-cell telephones, BUG-66a5e4aa) take that phone fitted to
# each of their runs (PHONES_FITTED, room_cover.fitted_piece).
PHONES_LEFT_OUT = []
# The rooms whose telephone is 9F's phone on its table fitted to each of their runs (rooms.json `fitted`, the owner's ruling of 12-14).
PHONES_FITTED = ["SilphCo_2F", "SilphCo_4F", "SilphCo_7F", "SilphCo_11F", "FiveIsland_RocketWarehouse"]


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def import_folder():
    for path in (os.environ.get("ROOMS_MANIFEST"), os.path.join(PROTO, "assets", "letsgo", "rooms", "rooms.json")):
        if path and os.path.exists(path):
            return os.path.dirname(path)
    raise unittest.SkipTest("no room import here: the real-data check of every built room runs where Setup's room import has run")


class NoInvisibleWalls(unittest.TestCase):
    def test_every_blocking_cell_of_every_built_room_is_drawn(self):
        folder = import_folder()
        rooms = json.load(open(os.path.join(folder, "rooms.json"), encoding="utf-8"))["rooms"]
        plans = load("room-plans.json")["rooms"]
        kinds = load("room-kinds.json")["kinds"]
        world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
        # A released room keeps a piece scaled below the bound (models.rs); any other room leaves it out, and its cells must be covered.
        released = {r["map"] for r in load("rooms.json")["rooms"] if r.get("released")}
        checked = 0
        for name, entry in sorted(rooms.items()):
            if "pieces" not in entry or name not in plans or name not in world:
                continue
            bare = room_cover.bare_cells(world[name], plans[name], entry, kinds, folder, name in released)
            filled = {tuple(f["at"]) for f in entry.get("fill", [])}
            left = sorted(c for c in bare if c not in filled and (name, c) not in KNOWN and bare[c][0] not in room_cover.NOT_FILLED)
            for c in sorted(c for c in bare if bare[c][0] in room_cover.NOT_FILLED):
                print(f"known, not filled: {name} {c}: {bare[c][0]}: {room_cover.NOT_FILLED[bare[c][0]]}")
            self.assertEqual(left, [], f"{name}: bare blocking cells with nothing drawn {left}")
            # The game covers a filled cell with the room's own piece of that kind (never a flat block): the kind has a piece of its own.
            for f in entry.get("fill", []):
                art = entry["pieces"].get(f.get("kind"), {})
                joined = any(a.get("joined_into") == f.get("kind") or a.get("joins") == f.get("kind") for a in entry["pieces"].values())
                self.assertTrue(art.get("path") or joined, f"{name}: the fill at {f['at']} names {f.get('kind')}, a kind with no piece to stand")
                self.assertNotIn("color", f, f"{name}: a fill carries a flat colour")
            checked += 1
        self.assertGreater(checked, 50)

    def test_every_built_rooms_telephone_is_a_piece_of_its_own(self):
        """Let's Go names its phone an "extension" (bm_extension01 in the Celadon Condominiums, bm_extension01_grp on each Silph Co. floor):
        a word of the telephone kind. Over the import, every built room whose plan has a telephone has a piece of the kind, never none (the
        game stood flat blocks on the cells of a kind with no piece): 18 rooms (the Rocket Warehouse since BUG-a75f8d23). FireRed's telephone is two cells (a phone on its table); a
        phone found with a table under it that fits is drawn. Where none fits its cells within the bound (RC-19) the piece is left out
        (`unbound`) and its cells show blocks, as every unbound piece's do: a Silph Co. floor's own phones stand on desks the importer does
        not take as their base, so it takes another floor's, 9F's phone on its table, from its own building (RC-3b), where that fits, and
        that phone fitted to each of its runs where it does not (PHONES_FITTED).
        The Rocket Hideout's four floors and the Celadon Department Store 1F take a phone alone by corrections row (the store's two by two
        telephone: a phone on a table would stand against the wall and leave its south row open)."""
        folder = import_folder()
        rooms = json.load(open(os.path.join(folder, "rooms.json"), encoding="utf-8"))["rooms"]
        plans = load("room-plans.json")["rooms"]
        self.assertIn("extension", load("room-kinds.json")["kinds"]["telephone"]["letsgo"])
        phones = sorted(n for n, e in rooms.items() if "pieces" in e and any(p["kind"] == "telephone" for p in plans.get(n, [])))
        self.assertEqual([n for n in phones if not rooms[n]["pieces"].get("telephone", {}).get("path")], [])
        self.assertEqual(len(phones), 18, phones)
        left_out = sorted(n for n in phones if "unbound" in rooms[n]["pieces"]["telephone"])
        self.assertEqual(left_out, sorted(PHONES_LEFT_OUT), "a room's telephone left out (RC-19) is named in PHONES_LEFT_OUT")
        fitted = sorted(n for n in phones if rooms[n]["pieces"]["telephone"].get("fitted"))
        self.assertEqual(fitted, sorted(PHONES_FITTED), "a room's telephone fitted to its runs is named in PHONES_FITTED")
        print("telephones drawn:", [n for n in phones if n not in left_out], "left out (RC-19, FA-9 rows wanted):", left_out)

    def test_every_way_up_reaches_its_height_and_is_whole(self):
        folder = import_folder()
        rooms = json.load(open(os.path.join(folder, "rooms.json"), encoding="utf-8"))["rooms"]
        plans = load("room-plans.json")["rooms"]
        world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
        for name, entry in sorted(rooms.items()):
            if "pieces" not in entry or name not in plans or name not in world:
                continue
            blocked = room_cover.blocked_cells(world[name])
            cache = {}
            for p in plans[name]:
                if p["kind"] not in ("stairs up", "stairs"):
                    continue
                if p["kind"] in entry.get("left_out", {}):
                    continue   # D-1023: no flight fits its cells unscaled: no piece, the cells keep the room's floor (the import lists it with its parts)
                art = entry["pieces"].get(p["kind"], {})
                cover = room_cover.piece_cover(entry, p, "structure", folder, cache, blocked)
                cells = [tuple(c) for c in p["cells"] if tuple(c) in blocked]
                share = sum(cover.values()) / len(cells) if cover and cells else 0.0
                if name in WAYS_KNOWN:
                    print(f"known way up: {name} {p['kind']}: {WAYS_KNOWN[name]}")
                    continue
                if "cut" in art:
                    # D-1104: the room's own flight cut to its cells by vertical planes, unscaled (import_letsgo_rooms.cut_to_cells): it rises as far
                    # as its cells' share of the flight does (Silph Co.'s flights rise 1.8 m whole); it still stands over its cells.
                    self.assertGreaterEqual(share, 0.5, f"{name} {p['kind']}: {art.get('source')} stands over {share:.2f} of its cells")
                    continue
                self.assertGreaterEqual(art["size"][1], 0.9 * 2.8, f"{name} {p['kind']}: {art.get('source')} does not reach the height a way up leads to")
                self.assertGreaterEqual(share, 0.5, f"{name} {p['kind']}: {art.get('source')} stands over {share:.2f} of its cells (a rail or a pole, not stairs)")

    def test_a_counter_shorter_than_its_cells_is_covered_where_it_falls_short(self):
        """The Pewter Museum's reception counter (FireRed's wall between the two halves): one whole counter over a 3 x 8 group whose own
        geometry stands over only part of it. With a stand-in counter piece (a box 1 m wide, 5 m deep, 0.7 high, laid over the group as
        the import lays it) the cells it does not stand over are bare, and the import covers each of them."""
        plans = load("room-plans.json")["rooms"]
        world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
        kinds = load("room-kinds.json")["kinds"]
        name = "PewterCity_Museum_1F"
        box = lambda x0, x1, z0, z1, h: [((x0, 0.0, z0), (x1, 0.0, z0), (x1, h, z1)), ((x0, 0.0, z0), (x1, h, z1), (x0, h, z1))]
        # a thin slab down the middle of a piece 2.8 wide, 5 deep, standing 0.7 high
        tris = box(-0.5, 0.5, -2.5, 2.5, 0.7)
        real = room_cover.read_glb
        room_cover.read_glb = lambda path: tris
        try:
            entry = {"pieces": {"counter": {"path": "x/counter.glb", "size": [2.8, 0.7, 5.0], "whole": True, "squeeze": [1.0, 1.0]}}}
            only = [p for p in plans[name] if p["kind"] == "counter"]
            bare = room_cover.bare_cells(world[name], only, entry, kinds, "x")
        finally:
            room_cover.read_glb = real
        self.assertTrue(bare, "a counter whose geometry leaves its cells open has bare cells")
        self.assertTrue(all(k == "counter" for k, _ in bare.values()))
        # the cells it falls short of are those at the group's ends, away from the centre rows
        self.assertIn((15, 2), bare)

    def test_a_piece_below_the_bound_is_drawn_whole_and_covers_its_cells_as_any_piece_does(self):
        """furn-never-left-out (changed on purpose, the owner's rule of 12-21: no furniture is left undrawn): a piece scaled below the bound (`unbound`) is drawn
        scaled whole in every room, as a released room always drew it (models.rs), so it covers its cells like any piece; none is bare for being unbound."""
        plans = load("room-plans.json")["rooms"]
        world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
        kinds = load("room-kinds.json")["kinds"]
        name = "PewterCity_Museum_1F"
        box = lambda x0, x1, z0, z1, h: [((x0, 0.0, z0), (x1, 0.0, z0), (x1, h, z1)), ((x0, 0.0, z0), (x1, h, z1), (x0, h, z1))]
        tris = box(-0.5, 0.5, -2.5, 2.5, 0.7)
        real = room_cover.read_glb
        room_cover.read_glb = lambda path: tris
        try:
            entry = {"pieces": {"counter": {"path": "x/counter.glb", "size": [2.8, 0.7, 5.0], "whole": True, "squeeze": [1.0, 1.0]}}}
            only = [p for p in plans[name] if p["kind"] == "counter"]
            drawn = room_cover.bare_cells(world[name], only, entry, kinds, "x")
            entry["pieces"]["counter"]["unbound"] = 0.3
            left = room_cover.bare_cells(world[name], only, entry, kinds, "x")
            kept = room_cover.bare_cells(world[name], only, entry, kinds, "x", released=True)
        finally:
            room_cover.read_glb = real
        blocked = room_cover.blocked_cells(world[name])
        cells = {tuple(c) for p in only for c in p["cells"] if tuple(c) in blocked}
        self.assertLess(len(drawn), len(cells))
        self.assertEqual(left, drawn)
        self.assertEqual(kept, drawn)

    def test_a_piece_against_the_wall_is_measured_where_the_game_stands_it(self):
        """RC-17 (#1109's follow-up): the game stands a piece the plan puts at a wall (`against_wall`, rooms.rs lay_piece) with its back to
        that wall, not on its cells' centre. A piece half as deep as its cells, measured centred, stands over half of each row and leaves none
        bare; stood at the wall, as the game draws it, it leaves its front row open, and the import covers those cells. The Celadon Department
        Store 1F's telephone (two by two cells, facing south from the north wall) with a stand-in piece 1.8 wide and 0.9 deep."""
        plans = load("room-plans.json")["rooms"]
        world = {m["source"]: m for m in json.load(open(game_data.data_file("world.json", PROTO), encoding="utf-8"))["maps"]}
        kinds = load("room-kinds.json")["kinds"]
        name = "CeladonCity_DepartmentStore_1F"
        phone = [p for p in plans[name] if p["kind"] == "telephone"]
        self.assertEqual([(p["side"], p.get("against_wall")) for p in phone], [("south", True)], "the plan stands the telephone at the north wall")
        box = lambda x0, x1, z0, z1, h: [((x0, 0.0, z0), (x1, 0.0, z0), (x1, h, z1)), ((x0, 0.0, z0), (x1, h, z1), (x0, h, z1))]
        tris = box(-0.9, 0.9, -0.45, 0.45, 0.7)
        real = room_cover.read_glb
        room_cover.read_glb = lambda path: tris
        try:
            entry = {"pieces": {"telephone": {"path": "x/telephone.glb", "size": [1.8, 0.7, 0.9]}}}
            at_wall = room_cover.bare_cells(world[name], phone, entry, kinds, "x")
            centred = room_cover.bare_cells(world[name], [dict(phone[0], against_wall=False)], entry, kinds, "x")
        finally:
            room_cover.read_glb = real
        blocked = room_cover.blocked_cells(world[name])
        front = {tuple(c) for c in phone[0]["cells"] if c[1] == max(q[1] for q in phone[0]["cells"]) and tuple(c) in blocked}
        self.assertEqual(centred, {}, "measured centred, the piece stands over half of every cell")
        self.assertTrue(front)
        self.assertEqual(set(at_wall), front, "stood at the wall, its front row is open")


if __name__ == "__main__":
    unittest.main()


def test_the_bar_cut_from_a_made_machine_has_closed_ends(tmp_path):
    # kp-room-furniture (BUG-9d78f3c7, the Rocket Warehouse): the bar cut from a machine made by rule was a tube open at both ends, so at the end of a run one
    # saw into it: thin slabs and floating sides. Each end of the bar is closed where the cut went through.
    import import_letsgo_rooms as rooms
    src, dst = str(tmp_path / 'machine.glb'), str(tmp_path / 'machine_run.glb')
    rooms.machine_piece(src, 3.0, 1.0)
    assert room_cover.straight_run(src, dst, cap=True)
    data = open(dst, 'rb').read()
    n = struct.unpack('<I', data[12:16])[0]
    j, binary = json.loads(data[20:20 + n]), data[28 + n:]
    ends = set()
    for mesh in j['meshes']:
        for p in mesh['primitives']:
            a = j['accessors'][p['attributes']['POSITION']]
            v = j['bufferViews'][a['bufferView']]
            pos = [struct.unpack_from('<3f', binary, v.get('byteOffset', 0) + 12 * i) for i in range(a['count'])]
            for t in range(0, len(pos), 3):
                xs = [q[0] for q in pos[t:t + 3]]
                for x in (-0.4, 0.4):
                    if all(abs(q - x) < 1e-5 for q in xs):
                        ends.add((p['material'], x))
    body = j['meshes'][0]['primitives'][0]['material']
    assert (body, -0.4) in ends and (body, 0.4) in ends, ends


def test_a_tables_middle_slab_is_no_bar(tmp_path):
    """BUG-9d78f3c7: the Rocket Warehouse's table has its legs at its ends, so the slab cut from its middle was the top alone; lifted to the floor it lay between the
    tables as a flat strip. A slab that does not reach the piece's floor is no bar: the table is laid whole."""
    import import_letsgo_rooms as rooms
    src, dst = str(tmp_path / 'table.glb'), str(tmp_path / 'run.glb')
    rooms.table_piece(src, 2.0, 1.0)
    assert room_cover.straight_run(src, dst) is None and not os.path.exists(dst)
    rooms.counter_piece(src, 2.0, 1.0, long=2.0)
    assert room_cover.straight_run(src, dst) is not None, 'a counter stands on the floor and is a bar'


def test_a_bank_with_a_gap_mid_way_still_gives_its_bar(tmp_path):
    """celadon-corner-red-boxes (BUG-0644938d): the Game Corner's slot bank is two halves with a gap between them, so the slab cut from its middle was empty and
    its bare cells stood as plain blocks in FireRed's colours. The bar is then cut from the middle of one half."""
    pos, idx = [], []
    for x0, x1 in ((-3.0, -0.6), (0.6, 3.0)):
        base = len(pos)
        pos += [(x, y, z) for x in (x0, x1) for y in (0.0, 1.0) for z in (-0.4, 0.4)]
        for face in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)):
            idx += [base + face[i] for i in (0, 1, 2, 0, 2, 3)]
    blob = b"".join(struct.pack("<3f", *p) for p in pos) + struct.pack("<%dH" % len(idx), *idx)
    head = json.dumps({"asset": {"version": "2.0"}, "buffers": [{"byteLength": len(blob)}],
                       "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 12 * len(pos)}, {"buffer": 0, "byteOffset": 12 * len(pos), "byteLength": 2 * len(idx)}],
                       "accessors": [{"bufferView": 0, "componentType": 5126, "count": len(pos), "type": "VEC3"}, {"bufferView": 1, "componentType": 5123, "count": len(idx), "type": "SCALAR"}],
                       "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}], "nodes": [{"mesh": 0}], "scenes": [{"nodes": [0]}], "scene": 0}).encode()
    head += b" " * (-len(head) % 4)
    blob += b"\0" * (-len(blob) % 4)
    src, dst = str(tmp_path / "bank.glb"), str(tmp_path / "run.glb")
    with open(src, "wb") as f:
        f.write(struct.pack("<3I", 0x46546C67, 2, 28 + len(head) + len(blob)) + struct.pack("<2I", len(head), 0x4E4F534A) + head + struct.pack("<2I", len(blob), 0x004E4942) + blob)
    size = room_cover.straight_run(src, dst)
    assert size and abs(size[0] - 0.8) < 1e-5 and abs(size[1] - 1.0) < 1e-5, size
