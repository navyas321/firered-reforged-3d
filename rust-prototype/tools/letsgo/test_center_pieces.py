"""0.17.2: every Pokemon Center draws the Cerulean Center's healing machine and PC terminal (the owner, 2026-12-05: Cerulean's look great,
Pewter's and Route 4's were broken). Reads the tracked tables only (rooms.json corrections, room-plans-released.json pins, room-plans.json
plans), so GitHub's check can run it with no game file."""
import json
import os

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
# D-1285 (the owner, 2026-12-20: the Centers' machinery is wrong): the healing machine is no longer the rack slice 0.17.2 copied into every Center
# (t007r06 machine#1, the owner's 12-05 pick); it is Let's Go's own kit machine by the kind table's rule (test_center_machines.py), so no Center has a
# hand row or a pin for it. The PC half of this test is unchanged.
PC = "r025r01/r025r0101_00:pc01_1"              # the Cerulean Center's PC: the real computer with its desk


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def centers():
    """The Centers' ground floors. A row the rule `center-up` wrote is the upstairs room (no machine, no PC, no plan of its own), so
    it has nothing to draw by this test's rule."""
    rooms = load("rooms.json")
    return [r["map"] for r in rooms["rooms"] if r.get("building") == "center" and r.get("rule") != "center-up"]


def hand_piece(corrections, room, kind_cell):
    return [c["piece"] for c in corrections if c["map"] == room and c.get("at") == list(kind_cell) and "piece" in c]


def test_every_center_draws_the_cerulean_machine_and_pc():
    rooms, plans, pins = load("rooms.json"), load("room-plans.json")["rooms"], load("room-plans-released.json")["rooms"]
    checked = {"healing machine": 0, "PC": 0}
    for room in centers():
        for e in plans[room]:
            if e["kind"] not in checked:
                continue
            want = PC
            if e["kind"] == "healing machine":
                assert hand_piece(rooms["corrections"], room, min(map(tuple, e["cells"]))) == [], f"{room}: a hand row for the healing machine"
                checked["healing machine"] += 1
                continue
            cell = min(map(tuple, e["cells"]))
            if room == "CeruleanCity_PokemonCenter_1F":
                continue                       # the reference itself
            hand = hand_piece(rooms["corrections"], room, cell)
            assert hand == [want], f"{room}: {e['kind']} at {cell}: hand piece {hand}, want {want}"
            checked[e["kind"]] += 1
    cer = pins["CeruleanCity_PokemonCenter_1F"]["pieces"]
    assert cer["PC"]["source"].startswith(PC)
    for room, d in pins.items():
        if room in centers() and "PokemonCenter" in room:
            for kind in ("PC",):
                if kind in d["pieces"]:
                    assert d["pieces"][kind] == cer[kind], f"{room}: pinned {kind} differs from Cerulean's: {d['pieces'][kind]}"
    print("Centers checked:", checked)
    assert checked["healing machine"] >= 5 and checked["PC"] >= 8, checked


def test_every_mart_counter_is_lets_gos_own_counter_along_the_whole_run():
    """0.17.2 (the owner, Cerulean Mart): the clerk's counter was two thin panels and wood caps with gaps between them. Each built Mart lays
    Let's Go's own counter bar (wood top and body, `counter_01`) once along each arm of FireRed's counter, so the run has no gap."""
    rooms, plans, pins = load("rooms.json"), load("room-plans.json")["rooms"], load("room-plans-released.json")["rooms"]
    marts = [r["map"] for r in rooms["rooms"] if r["map"].endswith("_Mart")]
    assert len(marts) >= 4, marts
    for room in marts:
        counters = [e for e in plans[room] if e["kind"] == "counter"]
        assert counters, f"{room}: no counter in the plan"
        hand = [c for c in rooms["corrections"] if c["map"] == room and c.get("piece", "").endswith(":counter_01")]
        assert hand, f"{room}: no hand row for Let's Go's counter"
        assert hand[0].get("quarter") == 0, f"{room}: the bar is laid as modelled (quarter 0)"
        pin = pins.get(room, {}).get("pieces", {}).get("counter")
        if pin:
            assert pin["source"].endswith(":counter_01"), f"{room}: pinned counter is {pin['source']}"
        # no gap in the run: every arm is a straight run of one cell's width and at most the bar's length (2.8 m: three cells), and two arms
        # that meet at a corner lie side by side (the rooms inset each cell by 0.04, so 0.08 apart), so the bar and the next bar touch.
        for e in counters:
            xs, zs = {c[0] for c in e["cells"]}, {c[1] for c in e["cells"]}
            assert min(len(xs), len(zs)) == 1 and max(len(xs), len(zs)) <= 3, f"{room}: the counter run {e['cells']} is not one straight bar's length"
