"""The alias table's rows files by rule from the places table (reports/design-2.0.0-places.md, part 1): one FireRed place standing on one zone is written.
A place on several zones, a zone with several places and a place the game does not have are listed, never guessed. A file that is there is left.
Run: python make_rows.py <design-2.0.0-places.md> <world.json>"""
import json
import os
import re
import sys

import alias


def make(table, places, folder):
    """`table`: the places table's text; `places`: the game's FireRed place ids. Returns (zones written, lines for what the rule cannot decide)."""
    part = table[table.index("\n## 1."):table.index("\n## 2.")]
    cells = [[c.strip() for c in line.split("|")[1:-1]] for line in part.split("\n") if line.startswith("| ")]
    on_zone = {c[0]: re.split(r"\s*[,+&]\s*", c[3]) for c in cells if c[0] != "zone" and len(c) > 3 and c[3] != "none"}
    zones_of = {}
    for zone, names in on_zone.items():
        for name in names:
            zones_of.setdefault(name, []).append(zone)
    listed = ["%s: no place of that name in the game (%s)" % (n, ", ".join(z)) for n, z in sorted(zones_of.items()) if n not in places]
    listed += ["%s: on %d zones (%s)" % (n, len(z), ", ".join(z)) for n, z in sorted(zones_of.items()) if len(z) > 1]
    listed += ["%s: %d places on one zone (%s)" % (z, len(n), ", ".join(n)) for z, n in sorted(on_zone.items()) if len(n) > 1]
    made = []
    for zone, names in sorted(on_zone.items()):
        path = os.path.join(folder, zone + ".json")
        if len(names) == 1 and names[0] in places and len(zones_of[names[0]]) == 1 and not os.path.exists(path):
            with open(path, "w", encoding="utf-8", newline="\n") as f:
                f.write(json.dumps({"zone": zone, "firered": names[0], "rows": []}) + "\n")
            made.append(zone)
    return made, listed


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8") as t, open(sys.argv[2], encoding="utf-8") as w:
        made, listed = make(t.read(), {m["id"] for m in json.load(w)["maps"]}, alias.ROWS)
    print("\n".join(listed))
    print("%d rows files written" % len(made))
