"""BUG-2a2af189 (the owner's photo of the Mart): the till, the standing signs and the clerk's things were taken along by a shelf run's glass sheet, so the
counter rule laid none of them on FireRed's counter. The first test uses a made-up model; the second makes the Viridian Mart and needs Let's Go's files."""
import json
import os
import tempfile

import pytest

import import_letsgo_rooms as R

U, F = R.UNIT, R.FLOOR_Y
HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))


def box(x0, x1, y0, y1, z0, z1):
    return ((x0 * U, x1 * U), (F + y0 * U, F + y1 * U), (z0 * U, z1 * U))


def test_what_stands_on_the_counter_is_the_counter_rules():
    names = {0: "counter_01", 1: "machine05_01", 2: "stationery03_1", 3: "a_showcase_glass", 4: "shelf_far"}

    class Model:
        def name(self, i):
            return names[i]

    extents = {0: box(1, 4, 0, 0.65, 3, 3.8), 1: box(1.2, 1.7, 0.65, 1.07, 3.1, 3.5), 2: box(2, 2.2, 0.64, 0.97, 3.1, 3.3),
               3: box(1, 6.7, 0.1, 1.9, 1, 3.8), 4: box(8, 9, 0.6, 1.0, 1, 1.4)}
    hosts, riders, stands, on_them = R.counter_load(Model(), set(extents), extents)
    assert hosts == [0] and sorted(riders) == [1, 2], (hosts, riders, stands, on_them)


@pytest.mark.skipif(not os.path.isdir(os.environ.get("FIRERED_LETSGO_ROMFS") or ""), reason="needs Let's Go's files (FIRERED_LETSGO_ROMFS)")
def test_the_viridian_mart_lays_its_till_and_signs_on_the_counter():
    rows = {r["map"]: r for r in json.load(open(os.path.join(PROTO, "rooms.json"), encoding="utf-8"))["rooms"]}
    tmp = tempfile.mkdtemp()
    run = R.RoomRun(os.environ["FIRERED_LETSGO_ROMFS"], os.path.join(tmp, "out"), PROTO, os.path.join(tmp, "work"))
    made = R.make_rooms(run, [rows["ViridianCity_Mart"]], log=lambda *a: None)
    laid = "+".join(e.get("source", "").partition(":")[2] for e in made["rooms"]["ViridianCity_Mart"]["extras"])
    assert "machine05_01" in laid and "stationery03" in laid, laid[:2000]
