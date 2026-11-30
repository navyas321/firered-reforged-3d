"""Read-only count for decision D-254: the moves Modern would add beyond FireRed's 354, and what each needs.

Reads, never writes them:
  - Pokemon Showdown at the pinned commit PINNED below (--showdown, required; another commit only with --any-commit):
    data/moves.ts, data/pokedex.ts, data/mods/gen7letsgo/{learnsets,moves}.ts, data/mods/gen8bdsp/{learnsets,moves}.ts
  - the original's include/constants/moves.h and src/data/battle_moves.h (--pokefirered).
Writes one Markdown report (--out). Every number in it is counted here; nothing is typed from memory.

(a) every move that a kind numbered 1 to 151 learns in Let's Go, or a kind numbered 152 to 386 learns in
    Brilliant Diamond, and that is not one of FireRed's 354 (by Showdown's move number);
(b) for each: a plain hit, a hit or status move with simple extras only (secondary status or stat change, a stat
    change, recoil, drain, priority, critical ratio, several hits, a flag FireRed does not have), other data-only
    effects, or code of its own (any on* handler, any *Callback, a condition block); and the FireRed move effect it
    would reuse where every FireRed move with the same data shape uses one effect;
(c) the totals.
Stdlib only, ASCII only.
"""
import argparse
import collections
import pathlib
import re
import subprocess
import sys

# The Showdown commit D-231 approved (data fetched and its hash recorded); the count is made only from it.
PINNED = "51d66c4"

STANDARD = {"num", "accuracy", "basePower", "category", "name", "pp", "priority", "flags", "target", "type",
            "contestType", "isNonstandard", "zMove", "maxMove", "isZ", "isMax", "secondary", "critRatio",
            "realMove", "noSketch", "desc", "shortDesc", "hasSheerForce"}
SIMPLE = {"secondary", "secondaries", "boosts", "self", "recoil", "drain", "status", "priority", "critRatio",
          "multihit", "flags+"}
# Flags that change what a move does through abilities or items in later games; FireRed has none of them.
NEW_FLAGS = {"punch", "sound", "bite", "pulse", "slicing", "bullet", "wind", "dance", "powder"}
CODE = re.compile(r"\bon[A-Z]\w*\s*[(:]|\w*Callback\s*[(:]|\bcondition\s*:\s*\{")


def entries(text):
    """Top-level entries of a Showdown data table: {id: body}. The files keep one tab per level."""
    out, key, body = {}, None, []
    for line in text.splitlines():
        m = re.match(r'^\t"?([\w-]+)"?: \{\s*$', line)
        empty = re.match(r'^\t"?([\w-]+)"?: \{\},\s*$', line)
        if key is None and empty:
            out[empty.group(1)] = ""
        elif key is None and m:
            key, body = m.group(1), []
        elif key is not None and line == "\t},":
            out[key] = "\n".join(body)
            key = None
        elif key is not None:
            body.append(line)
    return out


def top_keys(body):
    """The keys at the entry's own level (two tabs), with the rest of their line."""
    return {m.group(1): m.group(2).strip() for m in re.finditer(r"^\t\t(\w+): ?(.*)$", body, re.M)}


def block(body, key):
    """The text of a nested `key: { ... }` value at the entry's level, or its one-line value."""
    lines = body.splitlines()
    for i, line in enumerate(lines):
        if re.match(r"^\t\t" + key + r": ", line):
            if line.rstrip().endswith("{") or line.rstrip().endswith("["):
                out = []
                for nxt in lines[i + 1:]:
                    if re.match(r"^\t\t[}\]]", nxt):
                        break
                    out.append(nxt.strip())
                return " ".join(out)
            return line.split(":", 1)[1].strip().rstrip(",")
    return None


def learned(text, lo, hi, nums):
    """Moves learned (any way) by entries whose kind number is in [lo, hi]: {move: set of kind ids}."""
    out = collections.defaultdict(set)
    for kind, body in entries(text).items():
        if not lo <= nums.get(kind, -1) <= hi:
            continue
        for m in re.finditer(r"^\t\t\t(\w+): \[", body, re.M):
            out[m.group(1)].add(kind)
    return out


def shape(body):
    """The move's effect data, with power, type, accuracy and PP left out: what decides which effect it needs."""
    keys = top_keys(body)
    if CODE.search(body):
        return "code", sorted(set(CODE.findall(body)))
    extras = []
    for k, v in keys.items():
        if k in STANDARD and k not in SIMPLE:
            continue
        if k == "secondary" and v.startswith("null"):
            continue
        if k == "priority" and v.rstrip(",") == "0":
            continue
        if k == "critRatio" and v.rstrip(",") == "1":
            continue
        extras.append((k, re.sub(r"\s+", " ", block(body, k) or v).rstrip(",")))
    flags = re.findall(r"(\w+): 1", block(body, "flags") or "")
    new_flags = sorted(f for f in flags if f in NEW_FLAGS)
    if new_flags:
        extras.append(("flags+", ",".join(new_flags)))
    kinds = {k for k, _ in extras}
    status = keys.get("category", "").strip('",') == "Status"
    if not extras:
        return ("status, nothing else" if status else "plain hit"), []
    if kinds <= SIMPLE:
        return "simple extras", sorted(extras)
    return "other data", sorted(extras)


def signature(body):
    """The shape without the flags, for matching a FireRed move's effect."""
    kind, extras = shape(body)
    if kind == "code":
        return None
    status = top_keys(body).get("category", "").strip('",') == "Status"
    return (status, tuple((k, v) for k, v in extras if k != "flags+"))


def showdown_commit(path):
    """The full commit the Showdown checkout is at, or "" when it is not a git checkout."""
    try:
        return subprocess.check_output(["git", "-C", str(path), "rev-parse", "HEAD"], text=True, stderr=subprocess.DEVNULL).strip()
    except Exception:
        return ""


def main(argv=None):
    here = pathlib.Path(__file__).resolve()
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--showdown", required=True, help="a checkout of Pokemon Showdown at PINNED")
    ap.add_argument("--pokefirered", default=str(here.parents[1] / "reference" / "pokefirered"))
    ap.add_argument("--out", required=True, help="the Markdown report to write")
    ap.add_argument("--any-commit", action="store_true", help="for exploration only: count from another commit")
    a = ap.parse_args(argv)
    sd, pf = pathlib.Path(a.showdown), pathlib.Path(a.pokefirered)
    read = lambda p: p.read_text(encoding="utf-8")
    commit = showdown_commit(sd)
    if not commit.startswith(PINNED) and not a.any_commit:
        print(f"Showdown is at {commit or 'no commit'}, not the pinned {PINNED} (D-231); pass --any-commit to explore", file=sys.stderr)
        return 2
    commit = commit[:7]

    moves = entries(read(sd / "data/moves.ts"))
    num_of = {k: int(top_keys(b).get("num", "0").rstrip(",")) for k, b in moves.items()}
    by_num = {n: k for k, n in num_of.items() if n > 0}
    nums = {k: int(top_keys(b).get("num", "-1").rstrip(",")) for k, b in entries(read(sd / "data/pokedex.ts")).items()}

    # FireRed's 354: include/constants/moves.h, MOVE_POUND 1 to MOVE_PSYCHO_BOOST 354.
    fr = {int(n): name for name, n in re.findall(r"#define (MOVE_\w+) (\d+)", read(pf / "include/constants/moves.h"))
          if 1 <= int(n) <= 354}
    assert len(fr) == 354, len(fr)
    effects = dict(re.findall(r"\[(MOVE_\w+)\]\s*=\s*\{\s*\.effect = (EFFECT_\w+)", read(pf / "src/data/battle_moves.h")))
    fr_effect_by_sig = collections.defaultdict(set)
    for n, name in fr.items():
        sid = by_num.get(n)
        if sid and name in effects:
            sig = signature(moves[sid])
            if sig is not None:
                fr_effect_by_sig[sig].add(effects[name])

    lg = learned(read(sd / "data/mods/gen7letsgo/learnsets.ts"), 1, 151, nums)
    bd = learned(read(sd / "data/mods/gen8bdsp/learnsets.ts"), 152, 386, nums)
    lg_mod = entries(read(sd / "data/mods/gen7letsgo/moves.ts"))
    bd_mod = entries(read(sd / "data/mods/gen8bdsp/moves.ts"))
    partner = {"pikachustarter", "eeveestarter"}

    new = sorted(m for m in set(lg) | set(bd) if not 1 <= num_of.get(m, 0) <= 354)
    rows, totals = [], collections.Counter()
    for m in new:
        body = moves.get(m, "")
        kind, extras = shape(body) if body else ("not in moves.ts", [])
        sig = signature(body) if body else None
        reuse = ""
        if sig is not None and len(fr_effect_by_sig.get(sig, ())) == 1:
            reuse = next(iter(fr_effect_by_sig[sig]))
        keys = top_keys(body)
        only_partner = bool(lg.get(m)) and lg[m] <= partner and not bd.get(m)
        mods = [n for n, t in (("Let's Go", lg_mod), ("BDSP", bd_mod)) if m in t]
        rows.append(dict(move=m, name=keys.get("name", m).strip('",'), num=num_of.get(m, 0), kind=kind,
                         extras=extras, reuse=reuse, cat=keys.get("category", "").strip('",'),
                         lg=len({nums[k] for k in lg.get(m, ())}), bd=len({nums[k] for k in bd.get(m, ())}),
                         partner=only_partner, mods=mods))
        totals[kind] += 1
        totals["reuse an effect"] += bool(reuse)
        totals["partner forms only"] += only_partner

    order = ["plain hit", "simple extras", "status, nothing else", "other data", "code", "not in moves.ts"]
    out = [
        "# Modern's added moves: the count (D-254)",
        "",
        f"Made by `rust-prototype/tools/modern_moves_count.py` (read-only) from Pokemon Showdown at {commit} and the",
        "original's `include/constants/moves.h` and `src/data/battle_moves.h`. Every number here is the script's.",
        "Counts and kinds only.",
        "",
        "## Totals",
        "",
        f"- FireRed's moves: {len(fr)}.",
        f"- Moves learned by kinds 1 to 151 in Let's Go: {len(lg)}; by kinds 152 to 386 in Brilliant Diamond: {len(bd)}.",
        f"- **Not among FireRed's 354: {len(new)}** (learned by Let's Go's kinds 1-151: "
        f"{sum(1 for r in rows if r['lg'])}; by Brilliant Diamond's kinds 152-386: {sum(1 for r in rows if r['bd'])}).",
        f"- Of these, learned only by Let's Go's partner Pikachu or Eevee: {totals['partner forms only']}.",
    ]
    for k in order:
        if totals[k]:
            out.append(f"- {k}: {totals[k]}")
    out += [f"- Would reuse a FireRed move effect (every FireRed move of the same data shape uses one): "
            f"{totals['reuse an effect']}", "",
            "## How each move is sorted", "",
            "- **plain hit**: a damaging move with nothing but power, type, accuracy, PP and the usual flags.",
            "- **simple extras**: only these, alone or together: a secondary effect (status, stat change, flinch), a "
            "stat change, the user's own stat change, recoil, drain, a status, priority, a higher critical ratio, "
            "several hits, a flag FireRed does not have (" + ", ".join(sorted(NEW_FLAGS)) + ").",
            "- **status, nothing else**: a status move with none of the above (its effect is in its target data).",
            "- **other data**: no code, but data FireRed's moves do not use (named in the row).",
            "- **code**: Showdown gives it an on* handler, a *Callback or a condition block (named in the row).",
            "- **FireRed effect**: shown only when every one of FireRed's 354 with the same data shape (power, type, "
            "accuracy and PP aside) has one and the same effect in battle_moves.h.", "",
            "## The moves", "",
            "| Move | No. | Category | LG kinds | BDSP kinds | Sort | What it carries | FireRed effect | Note |",
            "|---|---|---|---|---|---|---|---|---|"]
    for r in sorted(rows, key=lambda r: (order.index(r["kind"]), r["name"])):
        carries = "; ".join(f"{k}: {v}" if isinstance(v, str) else f"{k}" for k, v in r["extras"]) if r["kind"] != "code" \
            else ", ".join(x.strip(" :(") for x in r["extras"])
        note = ", ".join((["partner forms only"] if r["partner"] else []) + [f"changed in the {x} mod" for x in r["mods"]])
        out.append(f"| {r['name']} | {r['num']} | {r['cat']} | {r['lg'] or ''} | {r['bd'] or ''} | {r['kind']} | "
                   f"{carries.replace('|', '/')} | {r['reuse']} | {note} |")
    pathlib.Path(a.out).parent.mkdir(parents=True, exist_ok=True)
    pathlib.Path(a.out).write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"{len(new)} moves not among FireRed's 354; " + ", ".join(f"{k} {totals[k]}" for k in order if totals[k])
          + f"; reuse an effect {totals['reuse an effect']}; partner only {totals['partner forms only']} -> {a.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
