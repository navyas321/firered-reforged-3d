"""Read-only ranking for D-275: FireRed's hold effects by how many trainers' and wild Pokemon hold them.

Reads, never writes them (all under --pokefirered, the original's source):
  - include/constants/hold_effects.h   the hold effects, in their order (67 in FireRed)
  - src/data/items.json                each item's holdEffect
  - src/data/trainers.h                trainer -> party
  - src/data/trainer_parties.h         each party member's heldItem
  - data/maps/*/scripts.inc, data/scripts/*.inc   the trainers a script really battles (trainerbattle ...)
  - src/vs_seeker.c                    the VS Seeker rematch teams (sRematches)
  - src/data/pokemon/species_info.h    each kind's itemCommon / itemRare (a wild one holds it 50% / 5%)
  - src/data/wild_encounters.json      the kinds met wild in FireRed (base_label ending _FireRed)
Writes one Markdown report (--out). Every number in it is counted here.

Order of the ranking: party members of battled trainers holding the effect, then kinds met wild in FireRed that can
hold it, then the effect's place in hold_effects.h. Trainers no script battles (Ruby/Sapphire leftovers in
trainers.h) are counted in a column of their own and not ranked.
Stdlib only, ASCII only.
"""
import argparse
import collections
import json
import pathlib
import re
import sys

TRAINER_USE = re.compile(r"\btrainerbattle\w*\s+(TRAINER_\w+)")


def hold_effects(text):
    return [m.group(1) for m in re.finditer(r"#define\s+(HOLD_EFFECT_\w+)\s+\d+", text)]


def item_effects(items_json):
    return {i["itemId"]: i["holdEffect"] for i in items_json["items"]}


def parties(text):
    """{party name: [(species, held item), ...]} from trainer_parties.h. A party ends at its own "};": a dummy party
    is one line ({DUMMY_TRAINER_MON};) and must not take in the party after it."""
    out = {}
    for m in re.finditer(r"(sParty_\w+)\[\]\s*=\s*\{(.*?)\};", text, re.S):
        mons = []
        for body in re.findall(r"\{(.*?)\}", m.group(2), re.S):
            species = re.search(r"\.species\s*=\s*(SPECIES_\w+)", body)
            item = re.search(r"\.heldItem\s*=\s*(ITEM_\w+)", body)
            if species:
                mons.append((species.group(1), item.group(1) if item else "ITEM_NONE"))
        out[m.group(1)] = mons
    return out


def trainers(text):
    """{TRAINER_X: party name} from trainers.h."""
    out = {}
    for m in re.finditer(r"\[(TRAINER_\w+)\]\s*=\s*\{(.*?)\n    \},", text, re.S):
        p = re.search(r"\.party\s*=\s*\w+\((sParty_\w+)\)", m.group(2))
        if p:
            out[m.group(1)] = p.group(1)
    return out


def battled(script_texts, vs_seeker_c=""):
    """Trainers some script battles, plus every VS Seeker rematch team (vs_seeker.c sRematches), which no script
    names: the rematch looks its team up in that table."""
    used = set()
    for t in script_texts:
        used.update(TRAINER_USE.findall(t))
    table = re.search(r"sRematches\[\]\s*=\s*\{(.*?)\n\};", vs_seeker_c, re.S)
    if table:
        used.update(re.findall(r"\bTRAINER_\w+", table.group(1)))
    return used


def wild_items(text):
    """{SPECIES_X: (common, rare)} from species_info.h."""
    out = {}
    for m in re.finditer(r"\[(SPECIES_\w+)\]\s*=\s*\{(.*?)\n    \},", text, re.S):
        c = re.search(r"\.itemCommon\s*=\s*(ITEM_\w+)", m.group(2))
        r = re.search(r"\.itemRare\s*=\s*(ITEM_\w+)", m.group(2))
        out[m.group(1)] = (c.group(1) if c else "ITEM_NONE", r.group(1) if r else "ITEM_NONE")
    return out


def firered_wild_species(wild_json):
    kinds = set()
    for group in wild_json["wild_encounter_groups"]:
        for e in group.get("encounters", []):
            if not e.get("base_label", "").endswith("_FireRed"):
                continue
            for key, field in e.items():
                if isinstance(field, dict):
                    kinds.update(m["species"] for m in field.get("mons", []))
    return kinds


def rank(effects, items, party_of, party_mons, used, wild, wild_kinds):
    rows = {e: collections.Counter() for e in effects}
    names = collections.defaultdict(set)
    for item, effect in items.items():
        if effect in rows and effect != "HOLD_EFFECT_NONE":
            names[effect].add(item)
    for trainer, party in party_of.items():
        held = [items.get(i, "HOLD_EFFECT_NONE") for _, i in party_mons.get(party, []) if i != "ITEM_NONE"]
        col = "battled" if trainer in used else "unused"
        for effect in held:
            rows[effect][col + "_mons"] += 1
        for effect in set(held):
            rows[effect][col + "_trainers"] += 1
    for kind, (common, rare) in wild.items():
        for slot, item in (("common", common), ("rare", rare)):
            if item == "ITEM_NONE":
                continue
            effect = items.get(item, "HOLD_EFFECT_NONE")
            rows[effect]["wild_kinds_all"] += 1
            if kind in wild_kinds:
                rows[effect]["wild_kinds_firered"] += 1
    order = sorted((e for e in effects if e != "HOLD_EFFECT_NONE"),
                   key=lambda e: (-rows[e]["battled_mons"], -rows[e]["wild_kinds_firered"], effects.index(e)))
    return order, rows, names


def report(order, rows, names, source):
    lines = [
        "# FireRed's hold effects ranked by who holds them (D-275)",
        "",
        "Made by `tools/held_items_rank.py --pokefirered <the original's source> --out <this file>` (read-only, stdlib)"
        f" over `{source}`. Ranked by: party members of trainers some script battles, then kinds met wild in FireRed",
        "that can hold it (itemCommon 50%, itemRare 5%), then the order of hold_effects.h. \"Unused\" = trainers.h",
        "entries no script battles (left over from Ruby/Sapphire); not ranked.",
        "",
        "| # | Hold effect | Items | Members (battled trainers) | Battled trainers | Wild kinds in FireRed | Wild kinds, all |"
        " Members (unused trainers) |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for n, e in enumerate(order, 1):
        r = rows[e]
        items = ", ".join(sorted(i.replace("ITEM_", "") for i in names[e])) or "-"
        lines.append(f"| {n} | {e.replace('HOLD_EFFECT_', '')} | {items} | {r['battled_mons']} | {r['battled_trainers']} |"
                     f" {r['wild_kinds_firered']} | {r['wild_kinds_all']} | {r['unused_mons']} |")
    held = [e for e in order if rows[e]["battled_mons"] or rows[e]["wild_kinds_firered"]]
    lines += ["", f"Effects ranked: {len(order)}. Held by a battled trainer's Pokemon or a wild one in FireRed: {len(held)}."
              f" Neither: {len(order) - len(held)}.", ""]
    return "\n".join(lines)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--pokefirered", required=True, type=pathlib.Path)
    ap.add_argument("--out", required=True, type=pathlib.Path)
    a = ap.parse_args(argv)
    root = a.pokefirered
    read = lambda p: (root / p).read_text(encoding="utf-8")
    effects = hold_effects(read("include/constants/hold_effects.h"))
    items = item_effects(json.loads(read("src/data/items.json")))
    scripts = [p.read_text(encoding="utf-8") for p in sorted(root.glob("data/maps/*/scripts.inc"))]
    scripts += [p.read_text(encoding="utf-8") for p in sorted(root.glob("data/scripts/*.inc"))]
    order, rows, names = rank(effects, items, trainers(read("src/data/trainers.h")),
                              parties(read("src/data/trainer_parties.h")), battled(scripts, read("src/vs_seeker.c")),
                              wild_items(read("src/data/pokemon/species_info.h")),
                              firered_wild_species(json.loads(read("src/data/wild_encounters.json"))))
    a.out.write_text(report(order, rows, names, root.name), encoding="utf-8")
    print(f"{len(effects)} hold effects (with NONE); report {a.out}")


if __name__ == "__main__":
    sys.exit(main())
