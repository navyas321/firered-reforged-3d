"""Import FireRed's wild encounter tables from pinned pokefirered source (BL-3254).

The file holds both versions: an entry's base_label ends _FireRed or _LeafGreen where the two differ, and has no ending
where they agree (src/data/wild_encounters.json.txt wraps the _LeafGreen ones in `#ifdef LEAFGREEN` and the _FireRed ones
in `#ifdef FIRERED`). A FireRed build has no _LeafGreen entry, and GetCurrentMapWildMonHeaderId (wild_encounter.c 176)
takes the first header of the map: so a map's tables are those of its first entry that is not _LeafGreen. Each kind
of table is kept: land, water, rock smash and fishing (with its three rods' slots and chances).
"""
import json
import hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'

raw = (REF / 'src/data/wild_encounters.json').read_bytes()
source_hash = hashlib.sha256(raw).hexdigest()
data = json.loads(raw.decode('utf-8'))
group = data["wild_encounter_groups"][0]

fields = {f["type"]: f for f in group["fields"]}
leafgreen_skipped = 0
encounters = {}
seen = set()
for e in group["encounters"]:
    if "LeafGreen" in e["base_label"]:
        leafgreen_skipped += 1
        continue
    # Normalize map name: MAP_ROUTE1 -> route1, MAP_VIRIDIAN_FOREST -> viridian_forest
    map_key = e["map"].replace("MAP_", "").lower()
    if map_key in seen:
        continue  # the game takes the first header of a map (the Altering Cave's others are its variable's offsets)
    seen.add(map_key)
    entry = {}
    if "land_mons" in e and e["land_mons"]:
        entry["land"] = {
            "rate": e["land_mons"]["encounter_rate"],
            "slots": [
                {
                    "species": m["species"].replace("SPECIES_", "").title(),
                    "min_level": m["min_level"],
                    "max_level": m["max_level"]
                }
                for m in e["land_mons"]["mons"]
            ]
        }
    if "water_mons" in e and e["water_mons"]:
        entry["water"] = {
            "rate": e["water_mons"]["encounter_rate"],
            "slots": [
                {
                    "species": m["species"].replace("SPECIES_", "").title(),
                    "min_level": m["min_level"],
                    "max_level": m["max_level"]
                }
                for m in e["water_mons"]["mons"]
            ]
        }
    if "rock_smash_mons" in e and e["rock_smash_mons"]:
        entry["rock_smash"] = {
            "rate": e["rock_smash_mons"]["encounter_rate"],
            "slots": [
                {"species": m["species"].replace("SPECIES_", "").title(), "min_level": m["min_level"], "max_level": m["max_level"]}
                for m in e["rock_smash_mons"]["mons"]
            ]
        }
    if "fishing_mons" in e and e["fishing_mons"]:
        chances = fields["fishing_mons"]["encounter_rates"]
        entry["fishing"] = {
            "rate": e["fishing_mons"]["encounter_rate"],
            "slots": [
                {"species": m["species"].replace("SPECIES_", "").title(), "min_level": m["min_level"], "max_level": m["max_level"]}
                for m in e["fishing_mons"]["mons"]
            ],
            # ChooseWildMonIndex_Fishing: each rod draws among its own slots by these chances (wild_encounters.json fields)
            "rods": {rod: {"slots": idx, "chances": [chances[i] for i in idx]} for rod, idx in fields["fishing_mons"]["groups"].items()},
        }
    if entry:
        encounters[map_key] = entry

out_data = {
    "revision": REV,
    "encounters": encounters
}

(ROOT / 'data/encounters.json').write_text(json.dumps(out_data, indent=2) + '\n', encoding='utf-8')
(ROOT / 'data/encounters-provenance.json').write_text(json.dumps({
    "revision": REV,
    "source": "src/data/wild_encounters.json",
    "sha256": source_hash,
    "total_maps": len(encounters),
    "rule": "first entry of a map that is not _LeafGreen (a FireRed build has no _LeafGreen entry)",
    "leafgreen_entries_skipped": leafgreen_skipped
}, indent=2) + '\n', encoding='utf-8')

print(f"Imported wild encounters for {len(encounters)} maps.")
