"""Read-only facts for 0.9.0 "A real world" (Q3 c): the people on the imported maps by FireRed picture, and the
Let's Go pack the game draws each with today, or none (the stand-in figure).

Reads, never writes them:
  --pokefirered     the original's source: data/maps/*/map.json (object_events, their graphics_id)
  --import-world    a tools/import_world.py: its NAMES dict is the imported maps
  --models-rs       src/models.rs: npc_key(), FireRed picture -> the game's model key
  --trainers-tool   tools/letsgo/import_letsgo_trainers.py: PACKS, model key -> Let's Go pack
Writes one Markdown part (--out). Clones are left out (a neighbour map's object seen across a border, SO-3).
A picture with no model key is drawn as the stand-in figure (presentation.rs: character(..., None)); a key with no
pack is a Pokemon's model or another import's, named as such.
Stdlib only, ASCII only.
"""
import argparse
import collections
import json
import pathlib
import re
import sys

NAMED = {
    "OBJ_EVENT_GFX_MOM": "Mom",
    "OBJ_EVENT_GFX_PROF_OAK": "Professor Oak",
    "OBJ_EVENT_GFX_RIVAL": "the rival",
    "OBJ_EVENT_GFX_BLUE": "the rival (Champion)",
    "OBJ_EVENT_GFX_NURSE": "the nurse",
}


def names_in(text):
    start = text.index("NAMES = {")
    end = text.index("\n}", start)
    return re.findall(r"'(\w+)'\s*:", text[start:end])


def npc_keys(models_rs):
    """{OBJ_EVENT_GFX_*: key} from the match in npc_key()."""
    body = models_rs[models_rs.index("fn npc_key("):]
    body = body[: body.index("_ => return None")]
    out = {}
    for pics, key in re.findall(r'((?:"OBJ_EVENT_GFX_\w+"\s*\|?\s*)+)=>\s*"(\w+)"', body):
        for p in re.findall(r'"(OBJ_EVENT_GFX_\w+)"', pics):
            out[p] = key
    return out


def packs(tool):
    block = tool[tool.index("PACKS = {"): tool.index("}", tool.index("PACKS = {"))]
    return dict(re.findall(r"'(\w+)':\s*'(\w+)'", block))


def people(root, folders):
    """{picture: Counter(folder)} over the maps' object events, clones left out."""
    out = collections.defaultdict(collections.Counter)
    for f in folders:
        p = root / "data/maps" / f / "map.json"
        if not p.exists():
            continue
        for o in json.loads(p.read_text(encoding="utf-8")).get("object_events", []):
            if o.get("type") == "clone" or "graphics_id" not in o:
                continue
            out[o["graphics_id"]][f] += 1
    return out


def report(by_pic, keys, pack_of, how):
    rows = sorted(by_pic.items(), key=lambda kv: (-sum(kv[1].values()), kv[0]))
    total = sum(sum(c.values()) for _, c in rows)
    drawn = lambda pic: keys.get(pic)
    stand_in = [(pic, c) for pic, c in rows if not drawn(pic)]
    out = ["## (c) People: the imported maps' object events by FireRed picture", "", how, "",
           f"Objects (clones left out): {total}; pictures: {len(rows)}; drawn with a model today: "
           f"{sum(1 for p, _ in rows if drawn(p))} pictures, {sum(sum(c.values()) for p, c in rows if drawn(p))} objects; "
           f"drawn as the stand-in figure: {len(stand_in)} pictures, {sum(sum(c.values()) for _, c in stand_in)} objects.", "",
           "| Picture | Who | Objects | Maps | Model key today | Let's Go pack |", "|---|---|---|---|---|---|"]
    for pic, c in rows:
        key = drawn(pic)
        pack = pack_of.get(key, "-" if not key else "(not a trainer pack: a Pokemon's model or another import)")
        out.append(f"| {pic.replace('OBJ_EVENT_GFX_', '')} | {NAMED.get(pic, '')} | {sum(c.values())} | {len(c)} | {key or 'none: stand-in'} | {pack} |")
    out += ["", "### Drawn as the stand-in figure today, most objects first", ""]
    for pic, c in stand_in:
        where = ", ".join(f"{m} {n}" if n > 1 else m for m, n in sorted(c.items()))
        out.append(f"- {pic.replace('OBJ_EVENT_GFX_', '')} ({sum(c.values())}){' - ' + NAMED[pic] if pic in NAMED else ''}: {where}")
    out += ["", "### The named people", ""]
    for pic, who in NAMED.items():
        c = by_pic.get(pic, collections.Counter())
        key = drawn(pic)
        out.append(f"- {who} ({pic.replace('OBJ_EVENT_GFX_', '')}): {sum(c.values())} object(s) on {len(c)} map(s)"
                   f" ({', '.join(sorted(c)) or 'none'}); drawn with {('the pack ' + pack_of[key]) if key in pack_of else ('the key ' + key) if key else 'the stand-in figure'}.")
    return "\n".join(out) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--pokefirered", required=True, type=pathlib.Path)
    ap.add_argument("--import-world", required=True, type=pathlib.Path)
    ap.add_argument("--models-rs", required=True, type=pathlib.Path)
    ap.add_argument("--trainers-tool", required=True, type=pathlib.Path)
    ap.add_argument("--out", required=True, type=pathlib.Path)
    a = ap.parse_args(argv)
    rd = lambda p: p.read_text(encoding="utf-8")
    by_pic = people(a.pokefirered, names_in(rd(a.import_world)))
    how = ("Made by `tools/people_facts.py --pokefirered <the original's source> --import-world <tools/import_world.py>"
           " --models-rs <src/models.rs> --trainers-tool <tools/letsgo/import_letsgo_trainers.py> --out <file>`"
           " (read-only, stdlib). " + " ".join(__doc__.split("\n\n")[1].split("\n")[-4:]).strip())
    a.out.write_text(report(by_pic, npc_keys(rd(a.models_rs)), packs(rd(a.trainers_tool)), how), encoding="utf-8")
    print(f"{sum(sum(c.values()) for c in by_pic.values())} objects, {len(by_pic)} pictures; report {a.out}")


if __name__ == "__main__":
    sys.exit(main())
