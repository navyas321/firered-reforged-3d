"""Wave 2's hand rows foreseen: each FireRed place's events by kind against the spots its zone holds (the places table's "holds" column: P people, T trainers,
I items, S spots that answer to A, G step boxes, W doors, C cut trees, B boulders). A kind with more events than spots goes by the landmark rule or needs a row.
Run: python census.py <design-2.0.0-places.md> <world.json> <out.tsv>"""
import json
import re
import sys

import alias
import anchors

LETTERS = {"P": "person", "T": "trainer", "I": "item", "S": "sign", "G": "trigger", "W": "warp", "C": "cut_tree", "B": "boulder"}


def holds(text):
    return {LETTERS[k]: int(n) for k, n in re.findall(r"\b([PTISGWCB])(\d+)\b", text)}


def count(place, held):
    """kind -> (FireRed's events, the zone's spots left for them). Doors, not mat cells; a person's count below zero (the table's own shares) is none."""
    events = anchors.events(place)
    found = {}
    for kind in ("person", "trainer", "item", "sign", "trigger", "cut_tree", "boulder"):
        found[kind] = sum(e["kind"] == kind for e in events)
    found["warp"] = len(anchors._doors([e for e in events if e["kind"] == "warp"]))
    out = {kind: (n, held.get(kind, 0)) for kind, n in found.items() if n or held.get(kind)}
    return out


def over(counted):
    return {kind: n - spots for kind, (n, spots) in counted.items() if n > spots}


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8") as f:
        part = f.read()
    part = part[part.index("\n## 1."):part.index("\n## 2.")]
    held = {c[0]: holds(c[2]) for c in ([x.strip() for x in line.split("|")[1:-1]] for line in part.split("\n") if line.startswith("| ")) if len(c) > 3}
    with open(sys.argv[2], encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    rows, totals = ["place\tzone\tkind\tfirered\tzone_spots\tover"], {}
    for name, zone in sorted(alias.read().zone_of.items()):
        for kind, (n, spots) in sorted(count(maps[name], held[zone]).items()):
            rows.append("%s\t%s\t%s\t%d\t%d\t%d" % (name, zone, kind, n, spots, max(n - spots, 0)))
            total = totals.setdefault(kind, [0, 0, 0])
            total[0] += n
            total[1] += max(n - spots, 0)
            total[2] += n > spots
    with open(sys.argv[3], "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(rows) + "\n")
    for kind, (n, more, places) in sorted(totals.items()):
        print("%s: %d events, %d without a spot of their kind, in %d places" % (kind, n, more, places))
