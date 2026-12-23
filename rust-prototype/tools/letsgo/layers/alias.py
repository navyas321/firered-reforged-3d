"""The alias table (design 2.0.0, section 2): "this FireRed place is that zone", with each zone's hand rows, one small file a zone under rows/.
A file: {"zone", "firered", "from" (left out: plan.come_from): the FireRed place its entrance is come from, "rows": [{"event", "spot" or "cell"}]}."""
import json
import os
from typing import NamedTuple

ROWS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "rows")


class Table(NamedTuple):
    zone_of: dict  # FireRed place -> zone
    files: dict  # zone -> its file's content


def read(folder=ROWS):
    zone_of, files = {}, {}
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        if data["zone"] + ".json" != name:
            raise ValueError("%s holds the rows of %s" % (name, data["zone"]))
        if data["firered"] in zone_of:
            raise ValueError("%s is named by %s and by %s" % (data["firered"], zone_of[data["firered"]], data["zone"]))
        zone_of[data["firered"]] = data["zone"]
        files[data["zone"]] = data
    return Table(zone_of, files)


def hand_rows(table):
    """The design's stop point: over 10 for wave 0's six places."""
    return sum(len(f["rows"]) for f in table.files.values())
