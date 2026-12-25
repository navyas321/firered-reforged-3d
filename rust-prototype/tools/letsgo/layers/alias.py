"""The alias table (design 2.0.0, section 2): "this FireRed place is that zone", with each zone's hand rows, one small file a zone under rows/.
A FireRed place Let's Go cuts in two is named by both zones' files, each with "cut": true (split.py shares it out).
A zone that holds two FireRed places (Route 21) names the second under "also" (split.shared gives each its part).
A file: {"zone", "firered", "from" (left out: plan.come_from): the FireRed place its entrance is come from, "rows": [{"event", "spot" or "cell"
or "from" (anchors.anchor)}]}."""
import json
import os
from typing import NamedTuple

ROWS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "rows")


class Table(NamedTuple):
    zone_of: dict  # FireRed place -> zone
    files: dict  # zone -> its file's content
    zones_of: dict  # FireRed place -> [its zones]: two for a place cut in two


def read(folder=ROWS):
    zone_of, files, zones_of = {}, {}, {}
    for name in sorted(os.listdir(folder)):
        if not name.endswith(".json"):
            continue
        with open(os.path.join(folder, name), encoding="utf-8") as f:
            data = json.load(f)
        if data["zone"] + ".json" != name:
            raise ValueError("%s holds the rows of %s" % (name, data["zone"]))
        if data["firered"] in zone_of and not (data.get("cut") and files[zone_of[data["firered"]]].get("cut")):
            raise ValueError("%s is named by %s and by %s" % (data["firered"], zone_of[data["firered"]], data["zone"]))
        for place in [data["firered"]] + data.get("also", []):
            zone_of.setdefault(place, data["zone"])
            zones_of.setdefault(place, []).append(data["zone"])
        files[data["zone"]] = data
    return Table(zone_of, files, zones_of)


def hand_rows(table):
    """The design's stop point: over 10 for wave 0's six places."""
    return sum(len(f["rows"]) for f in table.files.values())
