"""D-1403 on the owner's three rooms, on their real Let's Go models: what the shell and the walked-thing rules draw beside the pieces, by the parts' names and
FireRed's cells. Reading only: nothing of a room is written. Needs your own Let's Go files (FIRERED_LETSGO_ROMFS), else it is skipped.
usage: python -m pytest test_walked_things_real.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402

ROOMS = ("PalletTown_ProfessorOaksLab", "ViridianCity_PokemonCenter_1F", "ViridianCity_Mart")


def drawn(name, tmp_path, monkeypatch):
    """[(parts, (x, z) of its cell)] of what `shell_and_extras` draws for room `name` beside its pieces, the kinds rule (a) took, and what is dropped."""
    romfs = os.environ.get("FIRERED_LETSGO_ROMFS", "")
    if not os.path.isdir(os.path.join(romfs, "bin", "field", "model")):
        pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
    monkeypatch.setattr(R, "write_piece", lambda *a, **k: None)
    run = R.RoomRun(romfs, str(tmp_path / "out"), PROTO, str(tmp_path / "work"))
    room = next(r for r in run.rooms_data["rooms"] if r["map"] == name)
    fr, plan, table = run.world[name], run.plans[name], run.table
    R.ROOM[0] = name
    R.room_kinds(fr, table, run.rooms_data["corrections"])
    walkable = set(R.room_kinds.walkable)
    mdl = R.Model(romfs, room["letsgo"])
    texdir = R.textures_for(romfs, mdl.folder, run.work)
    R.fit_box(mdl, texdir)
    walked = walkable | {tuple(c) for p in plan for c in p["cells"] if table["kinds"].get(p["kind"], {}).get("class") in ("piece", "cushion")}
    floor = R.floor_cells_of(walkable, walked - walkable)
    fr_box = ((min(x for x, _ in floor), max(x for x, _ in floor) + 1), (min(z for _, z in floor), max(z for _, z in floor) + 1))
    taken = set()
    for picks in R.own_picks(mdl, plan, table["kinds"], fr_box, name).values():
        for p in picks.values():
            taken |= set(p.get("bones", [p["item"][2]]))
    taken = {mdl.objects[b][0] if b in mdl.objects else b for b in taken}
    seats = {}
    for p in plan:
        if R.seat_words(p["kind"]):
            seats.setdefault(p["kind"], []).append(p["cells"])
    surfaces = {tuple(c): 0.7 for p in plan if p["kind"] == "counter" for c in p["cells"]}
    dropped = []
    shell, extras = R.shell_and_extras(mdl, texdir, name, plan, table["kinds"], fr_box, walkable, {tuple(w["at"]) for w in fr.get("warps", [])}, taken, set(),
                                       run.dest, "read", people={tuple(n["at"]) for n in fr.get("npcs", [])}, surfaces=surfaces, seats=seats, dropped=dropped)
    cell = lambda at: (int(at[0]), int(at[1]))
    return (sorted((e["source"].split(":", 1)[1], cell(e["at"])) for e in extras), sorted((shell or {}).get("taken", [])), sorted(d.split(":", 1)[1] for d in dropped),
            sorted((shell or {}).get("sides", {})))


@pytest.mark.parametrize("name", ROOMS)
def test_what_is_drawn_beside_the_pieces_of_the_owners_three_rooms(name, tmp_path, monkeypatch):
    got = drawn(name, tmp_path, monkeypatch)
    print(name, json.dumps(got))
    with open(os.path.join(HERE, "walked_things_pinned.json"), encoding="utf-8") as f:
        assert json.loads(json.dumps(got)) == json.load(f)[name]
