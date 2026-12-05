"""0.26.0 step O1 (design MOVES-animation-overhaul.md MO-4, MO-10 to MO-17): writes move-o1.json, ONE row for each of the 354 FireRed
moves that says what the new look is made of, from data only: the move's STEP of strength (move-steps.json, MO-14 to MO-17), the
FORMS of our own kit its script's pictures stand for (move-parts.json, MO-2), its type's LANGUAGE (move-languages.json, MO-10 to
MO-13) and the SIGNATURE that tells it from every other move (MO-4). The signature is built up by a LADDER: each rung adds one more
thing that can be seen, and a move stops at the first rung where nobody else shares its signature, so two moves never look alike.

    python -I tools/gen_move_o1.py [decomp dir] [out file]    (defaults: reference/pokefirered, move-o1.json)

Only names, counts and frames are read from FireRed's scripts (tools/move_facts.py); nothing of any game is copied (MO-36 to MO-40).
The existing move-looks.json is not changed here: wiring these rows into the parts the game plays is step O2.
"""
import hashlib
import json
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import move_facts as mf

ROOT = Path(__file__).resolve().parents[1]
OHKO = {'MOVE_FISSURE', 'MOVE_GUILLOTINE', 'MOVE_HORN_DRILL', 'MOVE_SHEER_COLD'}
# The six moves that are big by name, whatever their power (MO-18).
SIGNATURE_MOVES = {'MOVE_AEROBLAST', 'MOVE_SACRED_FIRE', 'MOVE_DOOM_DESIRE', 'MOVE_PSYCHO_BOOST', 'MOVE_LUSTER_PURGE', 'MOVE_MIST_BALL'}
LADDER = ['forms', 'pictures', 'timing', 'tasks', 'body', 'stage']


def step_of(mid, power, category, steps):
    """The step 1 to 5 a move is dressed in: by its power at the table's edges; a status move 1; a one-hit knock-out 5."""
    if mid in OHKO or mid in SIGNATURE_MOVES:
        return 5
    if category == 'Status':
        return 1
    for row in steps['steps']:
        if row['power_to'] is not None and power <= row['power_to']:
            return row['step']
    return 5


def rungs(mid, fact, form_row, look, typ, step):
    """The things one move shows, one list for each rung of the ladder (each rung's list is part of the next one's signature)."""
    played = [(t, fr) for t, fr in fact['templates']]
    forms = [form_row[t]['form'] if t in form_row else 'glow' for t, _ in played]
    return {
        'forms': [typ, step, forms],
        'pictures': [[t for t, _ in played]],
        'timing': [[fr for _, fr in played], fact['frames']],
        'tasks': [fact['tasks'], sorted(fact['all_templates']), sorted(fact['all_tasks'])],
        'body': [look.get('body'), look.get('view'), look.get('size'), look.get('motion'), look.get('recipe')],
        'stage': [fact['backdrop'], fact['all_backdrop'], look.get('start'), look.get('end'), look.get('fast'), look.get('multi')],
    }


def build(decomp, modern, looks, parts, steps, languages):
    facts = mf.facts(decomp)
    form_row = parts['templates']
    rows = {}
    for mid, m in modern['moves'].items():
        fact = facts[mid]
        step = step_of(mid, m['power'], m['category'], steps)
        typ = m['type_name']
        look = looks['moves'][mid]
        rows[mid] = {'type': typ, 'step': step, 'rungs': rungs(mid, fact, form_row, look, typ, step),
                     'power': m['power'], 'by_damage': m['category'] != 'Status' and m['power'] == 0 and mid not in OHKO}
    # the ladder: add one rung at a time until a move's signature is alone
    sig = {mid: '' for mid in rows}
    level = {}
    undecided = set(rows)
    for depth, name in enumerate(LADDER, 1):
        for mid in rows:
            sig[mid] += json.dumps(rows[mid]['rungs'][name], sort_keys=True, separators=(',', ':')) + '|'
        count = Counter(sig[mid] for mid in undecided)
        # a move is settled when no OTHER move (settled or not) shares its signature at this depth
        everyone = Counter(sig[mid] for mid in rows)
        for mid in list(undecided):
            if everyone[sig[mid]] == 1:
                level[mid] = depth
                undecided.discard(mid)
    out = {}
    for mid, r in rows.items():
        digest = hashlib.sha1(sig[mid].encode()).hexdigest()[:12]
        out[mid] = {'type': r['type'], 'step': r['step'], 'power': r['power'], 'by_damage': r['by_damage'],
                    'forms': r['rungs']['forms'][2], 'settled_at': level.get(mid, 0), 'signature': digest}
    return {'format': 1, 'ladder': LADDER,
            'about': 'Made by tools/gen_move_o1.py; never edited by hand. One row for each of FireRed\'s 354 moves (MO-4): its '
                     'step of strength, the forms of the kit its script\'s pictures stand for, and the signature that no other '
                     'move has. settled_at is the rung of the ladder (1 to 6) where the move became unlike every other; 0 means '
                     'it never did.',
            'moves': out}


def load(root):
    j = lambda p: json.loads((root / p).read_text(encoding='utf-8'))
    return j('data/modern.json'), j('move-looks.json'), j('move-parts.json'), j('move-steps.json'), j('move-languages.json')


def main(argv):
    decomp = Path(argv[1]) if len(argv) > 1 else ROOT / 'reference' / 'pokefirered'
    out = Path(argv[2]) if len(argv) > 2 else ROOT / 'move-o1.json'
    doc = build(decomp, *load(ROOT))
    out.write_text(json.dumps(doc, indent=1) + '\n', encoding='utf-8', newline='\n')
    c = Counter(r['settled_at'] for r in doc['moves'].values())
    print(f'{len(doc["moves"])} moves; settled at rung', dict(sorted(c.items())))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv))
