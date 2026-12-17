"""0.26.0 step O1 (design MOVES-animation-overhaul.md section 1): the RECOUNT. Section 1a counts today's move-looks.json (how many moves
share one drawn look, how many parts a row has, how the recipes spread); section 1b counts FireRed's own scripts (tools/move_facts.py).
Writes move-recount.json, checked in, with the design page's numbers beside ours where it gave one.

    python -I tools/move_recount.py [out file]    (default: move-recount.json; reads the checked-in move-facts.json, no decompilation checkout)
"""
import json
import statistics
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import move_facts as mf

ROOT = Path(__file__).resolve().parents[1]


def screen_tasks_of(mid):
    """The move's screen tasks as they tell it from another move's (MO-4): the task, its kind, mode, arguments and frames, from data/move-screen-tasks.json."""
    doc = json.loads((ROOT / 'data' / 'move-screen-tasks.json').read_text(encoding='utf-8'))
    turns = doc.get('moves', doc).get(mid, {}).get('turns', [])
    return [{k: t.get(k) for k in ('task', 'kind', 'mode', 'args', 'frames')} for t in (turns[0].get('tasks', []) if turns else [])]


def look_key(row, with_colour=True, tasks=None):
    """What a viewer sees of a row: its parts (colours in), body motion, view and (MO-4) the screen tasks its script plays; the recipe's NAME is not seen."""
    parts = row['parts'] if with_colour else [{k: v for k, v in p.items() if k not in ('ramp',)} for p in row['parts']]
    return json.dumps([parts, row['body'], row['view'], row['motion']] + ([tasks] if tasks is not None else []), sort_keys=True)


def section_1a(looks, shipped):
    rows = {mid: looks['moves'][mid] for mid in shipped}
    groups = Counter(look_key(r, tasks=screen_tasks_of(mid)) for mid, r in rows.items())
    shared = sum(n for n in groups.values() if n > 1)
    recipes = Counter(r['recipe'] for r in rows.values())
    parts = [len(r['parts']) for r in rows.values()]
    return {
        'moves': len(rows),
        'drawn_looks': len(groups),
        'moves_sharing_a_look': shared,
        'largest_shared_group': max(groups.values()),
        'recipes_used': len(recipes),
        'recipe_sizes': dict(recipes.most_common()),
        'parts_per_row_median': statistics.median(parts),
        'parts_per_row_most': max(parts),
        'rows_of_three_parts_or_fewer': sum(1 for p in parts if p <= 3),
        'sizes': dict(Counter(r['size'] for r in rows.values())),
    }


def section_1b(decomp=None):
    facts = json.loads((ROOT / 'move-facts.json').read_text(encoding='utf-8'))['moves']
    return facts, mf.recount(facts)


def main(argv):
    out = Path(argv[1]) if len(argv) > 1 else ROOT / 'move-recount.json'
    looks = json.loads((ROOT / 'move-looks.json').read_text(encoding='utf-8'))
    facts, ours = section_1b()
    old = json.loads(out.read_text(encoding='utf-8')) if out.exists() else {}
    doc = {'format': 1,
           'about': 'Made by tools/move_recount.py; never edited by hand. 1a counts today\'s move-looks.json over the 354 FireRed '
                    'moves; 1b counts FireRed\'s own scripts, beside the numbers the design page gave (MOVES-animation-overhaul.md '
                    'section 1b).',
           '1a': section_1a(looks, facts),
           # the count of the looks before step O2 dressed the moves (kept as it was counted; never recounted)
           '1a_before_o2': old.get('1a_before_o2', old.get('1a')),
           '1b': {k: {'recount': v, 'design_page': mf.DESIGN[k]} for k, v in ours.items()}}
    out.write_text(json.dumps(doc, indent=1) + '\n', encoding='utf-8', newline='\n')
    print(json.dumps(doc['1a'], indent=1)); [print(k, v) for k, v in doc['1b'].items()]
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
