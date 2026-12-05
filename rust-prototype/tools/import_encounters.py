"""Import FireRed's wild encounter tables from pinned pokefirered source (BL-3254).

The file holds both versions: an entry's base_label ends _FireRed or _LeafGreen (at this pin every entry has one;
src/data/wild_encounters.json.txt wraps the _LeafGreen ones in `#ifdef LEAFGREEN` and the _FireRed ones in `#ifdef FIRERED`,
and any entry with no ending would be in both builds). A FireRed build has no _LeafGreen entry, and
GetCurrentMapWildMonHeaderId (wild_encounter.c 176) takes the first header of the map: so a map's tables are those of its
first entry that is not _LeafGreen. Each kind of table is kept: land, water, rock smash and fishing (with its three rods'
slots and chances).

Nothing is dropped without a trace. A map with more than one non-LeafGreen entry is read from the C's own rule, or the
import fails: the ALTERING CAVE has nine (wild_encounter.c 184-190 adds VAR_ALTERING_CAVE_WILD_SET to the header index,
NUM_ALTERING_CAVE_TABLES = 9), kept as `variants` with the variable that picks one; the TANOBY chambers give no header until
FLAG_SYS_UNLOCKED_TANOBY_RUINS (UnlockedTanobyOrAreNotInTanoby), kept as `gated_by` on each of them.

PX-1 (one shared table): the _LeafGreen entry of a map is kept slot by slot beside FireRed's as `lg` where it differs (a different kind or other levels);
a game that takes both versions' Pokemon (Modern, Custom) draws either, half each, FireRed original draws FireRed's alone.
"""
import json
import hashlib
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'

raw = (REF / 'src/data/wild_encounters.json').read_bytes()
source_hash = hashlib.sha256(raw).hexdigest()
data = json.loads(raw.decode('utf-8'))
group = data["wild_encounter_groups"][0]
fields = {f["type"]: f for f in group["fields"]}

# What the C does with the maps that have more than one header, or none until a flag.
c_text = (REF / 'src/wild_encounter.c').read_text(encoding='utf-8')
altering_cave = re.search(r'MAP_GROUP\(MAP_(SIX_ISLAND_ALTERING_CAVE)\)', c_text)[1].lower()
altering_var = re.search(r'VarGet\((VAR_ALTERING_CAVE_WILD_SET)\)', c_text)[1]
altering_count = int(re.search(r'#define NUM_ALTERING_CAVE_TABLES (\d+)', (REF / 'include/wild_encounter.h').read_text(encoding='utf-8'))[1])
tanoby_fn = c_text[c_text.index('static bool8 UnlockedTanobyOrAreNotInTanoby(void)\n{'):]
tanoby_flag = re.search(r'FlagGet\((FLAG_SYS_UNLOCKED_TANOBY_RUINS)\)', tanoby_fn)[1]
tanoby_maps = {m.lower() for m in re.findall(r'MAP_NUM\(MAP_(SEVEN_ISLAND_TANOBY_RUINS_\w+_CHAMBER)\)', tanoby_fn)}
assert len(tanoby_maps) == 7, tanoby_maps


def species_of(m):
    return {"species": m["species"].replace("SPECIES_", "").title(), "min_level": m["min_level"], "max_level": m["max_level"]}


def with_leafgreen(group, lg_group, lg, map_name, kind):
    """PX-1: where LeafGreen's entry holds another kind or other levels in a slot, the slot keeps it beside FireRed's as `lg` (a game that
    takes both versions' Pokemon splits the slot's chance evenly). A group the two entries do not shape alike, or whose rates differ, keeps
    FireRed's alone (nothing is invented). Returns the number of slots that differ."""
    if lg is None:
        return 0
    if not lg_group or lg_group["encounter_rate"] != group["rate"] or len(lg_group["mons"]) != len(group["slots"]):
        raise SystemExit(f'{map_name}: LeafGreen has a {kind} group of another rate or slot count than FireRed ({group["rate"]}, {len(group["slots"])} slots): the importer has no rule for it')
    n = 0
    for slot, m in zip(group["slots"], lg_group["mons"]):
        other = species_of(m)
        if other != slot:
            slot["lg"] = other
            n += 1
    return n


def tables_of(e, lg=None):
    map_name = e["map"].replace("MAP_", "").lower()
    entry = {}
    if "land_mons" in e and e["land_mons"]:
        entry["land"] = {"rate": e["land_mons"]["encounter_rate"], "slots": [species_of(m) for m in e["land_mons"]["mons"]]}
        shared_slots[0] += with_leafgreen(entry["land"], lg and lg.get("land_mons"), lg, map_name, "land")
    if "water_mons" in e and e["water_mons"]:
        entry["water"] = {"rate": e["water_mons"]["encounter_rate"], "slots": [species_of(m) for m in e["water_mons"]["mons"]]}
        shared_slots[0] += with_leafgreen(entry["water"], lg and lg.get("water_mons"), lg, map_name, "water")
    if "rock_smash_mons" in e and e["rock_smash_mons"]:
        entry["rock_smash"] = {"rate": e["rock_smash_mons"]["encounter_rate"], "slots": [species_of(m) for m in e["rock_smash_mons"]["mons"]]}
        shared_slots[0] += with_leafgreen(entry["rock_smash"], lg and lg.get("rock_smash_mons"), lg, map_name, "rock smash")
    if "fishing_mons" in e and e["fishing_mons"]:
        chances = fields["fishing_mons"]["encounter_rates"]
        entry["fishing"] = {
            "rate": e["fishing_mons"]["encounter_rate"],
            "slots": [species_of(m) for m in e["fishing_mons"]["mons"]],
            # ChooseWildMonIndex_Fishing: each rod draws among its own slots by these chances (wild_encounters.json fields)
            "rods": {rod: {"slots": idx, "chances": [chances[i] for i in idx]} for rod, idx in fields["fishing_mons"]["groups"].items()},
        }
        shared_slots[0] += with_leafgreen(entry["fishing"], lg and lg.get("fishing_mons"), lg, map_name, "fishing")
    # A LeafGreen group FireRed's entry lacks is as little to be dropped in silence.
    if lg is not None:
        for kind in ("land_mons", "water_mons", "rock_smash_mons", "fishing_mons"):
            if lg.get(kind) and not e.get(kind):
                raise SystemExit(f'{map_name}: LeafGreen has a {kind} group FireRed has not: the importer has no rule for it')
    return entry


leafgreen_skipped = 0
shared_slots = [0]  # slots that carry a LeafGreen kind or levels beside FireRed's (PX-1)
leafgreen_of = {}
by_map = {}
for e in group["encounters"]:
    if "LeafGreen" in e["base_label"]:
        leafgreen_skipped += 1
        leafgreen_of.setdefault(e["map"].replace("MAP_", "").lower(), []).append(e)
        continue
    # Normalize map name: MAP_ROUTE1 -> route1, MAP_VIRIDIAN_FOREST -> viridian_forest
    by_map.setdefault(e["map"].replace("MAP_", "").lower(), []).append(e)

encounters = {}
variants = 0
for map_key, entries in by_map.items():
    if len(entries) > 1:
        # Only the map the C's own code names, with the count it names; any other is a header nobody has sorted.
        assert map_key == altering_cave and len(entries) == altering_count, f'{map_key}: {len(entries)} FireRed headers the importer has no rule for'
    # PX-1: the map's LeafGreen header beside it. The ALTERING CAVE's nine LeafGreen headers differ in rate from FireRed's: it keeps FireRed's.
    lg_entries = leafgreen_of.get(map_key, [])
    lg = lg_entries[0] if len(entries) == 1 and len(lg_entries) == 1 else None
    entry = tables_of(entries[0], lg)  # the first header: what the C takes (and for the ALTERING CAVE, variable 0 or out of range)
    if not entry:
        continue
    if len(entries) > 1:
        entry["variants"] = {"picked_by": altering_var, "tables": [tables_of(v) for v in entries]}
        variants += len(entries) - 1
    if map_key in tanoby_maps:
        entry["gated_by"] = tanoby_flag
    encounters[map_key] = entry

# The kinds FireRed's scripts hand out or fight outside the wild tables (PX-16's reach test reads them): a gift (givemon, giveegg), a fixed
# battle (setwildbattle), an event battle (seteventmon: LUGIA, HO-OH and DEOXYS, which FireRed's own cartridge reaches only by the event tickets) and the
# kind a revived fossil is (setvar VAR_TEMP_1 before its givemon). Read from every script of the decomp.
script_gives = {}
for script in sorted((REF / 'data').rglob('*.inc')):
    for line in script.read_text(encoding='utf-8', errors='replace').splitlines():
        # LeafGreen's prize (the Game Corner's PINSIR) is in the script beside FireRed's; a FireRed build never offers it.
        if script.parent.name == 'CeladonCity_GameCorner_PrizeRoom' and 'SPECIES_PINSIR' in line:
            continue
        m = re.match(r'^\s*(givemon|giveegg|setwildbattle|seteventmon)\s+(SPECIES_\w+)', line) or re.match(r'^\s*setvar VAR_TEMP_1,\s+(SPECIES_\w+)', line)
        if m:
            how, species = (m[1], m[2]) if m.lastindex == 2 else ('fossil', m[1])
            script_gives.setdefault(species, set()).add(how)
script_gives = {species: sorted(how) for species, how in sorted(script_gives.items())}

out_data = {
    "revision": REV,
    "encounters": encounters,
    "script_gives": script_gives,
}

(ROOT / 'data/encounters.json').write_text(json.dumps(out_data, indent=2) + '\n', encoding='utf-8')
(ROOT / 'data/encounters-provenance.json').write_text(json.dumps({
    "revision": REV,
    "source": "src/data/wild_encounters.json",
    "sha256": source_hash,
    "total_maps": len(encounters),
    "rule": "first entry of a map that is not _LeafGreen (a FireRed build has no _LeafGreen entry); each slot where LeafGreen's entry differs keeps it as `lg` (PX-1)",
    "leafgreen_entries_skipped": leafgreen_skipped,
    "leafgreen_slots_kept_beside_firered": shared_slots[0],
    "headers_kept_as_variants": variants,
    "gated_maps": sorted(tanoby_maps)
}, indent=2) + '\n', encoding='utf-8')

print(f"Imported wild encounters for {len(encounters)} maps ({shared_slots[0]} slots with a LeafGreen kind beside FireRed's).")
