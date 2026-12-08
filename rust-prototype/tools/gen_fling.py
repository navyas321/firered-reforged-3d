"""added-moves-formula-rest: FLING's table, from the pinned simulator's data/items.ts: for every item with a `fling` entry its base power and what
it does to the target (a status, a flinch, a berry eaten, or code of its own). Writes data/fling-powers.json, keyed by the simulator's item id.
usage: python -I tools/gen_fling.py <pinned Showdown source> [out file]"""
import json
import re
import sys
from pathlib import Path


def table(text):
    out = {}
    for name, body in re.findall(r'\n\t(\w+): \{\n(.*?)\n\t\},', text, re.S):
        m = re.search(r'fling: \{(.*?)\n\t\t\},', body, re.S)
        berry = bool(re.search(r'isBerry: true', body))
        if not m and not berry:
            continue
        # sim/dex-items.ts 146: every berry flings at 10.
        inner = m.group(1) if m else 'basePower: 10,'
        row = {'power': int(re.search(r'basePower: (\d+)', inner).group(1))}
        status = re.search(r"status: '(\w+)'", inner)
        if status:
            row['status'] = status.group(1)
        if "volatileStatus: 'flinch'" in inner:
            row['flinch'] = True
        if 'effect(' in inner:
            row['effect'] = name
        if re.search(r'isBerry: true', body):
            row['berry'] = True
        out[name] = row
    return out


if __name__ == '__main__':
    src = Path(sys.argv[1])
    dest = Path(sys.argv[2]) if len(sys.argv) > 2 else Path(__file__).resolve().parent.parent / 'data' / 'fling-powers.json'
    rows = table((src / 'data/items.ts').read_text(encoding='utf-8'))
    dest.write_text(json.dumps(rows, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    print(f'{len(rows)} items with a fling entry')
