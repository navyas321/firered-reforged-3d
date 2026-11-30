"""The fine-tune step of the Pokemon import (owner, D-278; MODELS-import-faults-and-fixes.md section 3a, FT-1 to
FT-7): after the general rules, a table of corrections, one row per kind and thing corrected, from
model_tuning.json beside this file. The table holds only our own numbers and names (a resting translate, an offset,
a switch), nothing from a game file.

A row: {"pack": "pm0092_00", "part": "EyeL", "fix": "eye_rest_translate", "value": [u, v],
        "why": "what was wrong, in a few words", "pictures": "the before and after picture"}
Kinds of correction (FT-2), each added when a fault needs it:
- eye_rest_translate: the colour translate an eye rests at, where EY-4's rule cannot reach it.
- eye_pair_step: for a left and right eye pair (part "<left>/<right>", e.g. "LEye/REye"), the step both eyes move by where EY-10
  finds two equally small steps and does not choose (value: one of the tied steps, chosen by eye).
"""
import json, os

HERE = os.path.dirname(os.path.abspath(__file__))
TABLE = os.path.join(HERE, 'model_tuning.json')
KINDS = ('eye_rest_translate', 'eye_pair_step')


def load(path=TABLE):
    if not os.path.exists(path):
        # The table travels beside this script: an import without it would leave out every correction without a
        # word (0.7.6's Setup did, BL-3135), so the table's own place must hold it.
        if path == TABLE:
            raise FileNotFoundError('model_tuning: the fine-tune table is missing: %s' % path)
        return []
    with open(path, encoding='utf-8') as f:
        rows = json.load(f).get('rows', [])
    for r in rows:
        if r.get('fix') not in KINDS:
            raise ValueError('model_tuning: unknown kind of correction %r' % r.get('fix'))
        for k in ('pack', 'part', 'value', 'why'):
            if k not in r:
                raise ValueError('model_tuning: a row without %r: %r' % (k, r))
    return rows


_ROWS = None


def rows():
    global _ROWS
    if _ROWS is None:
        _ROWS = load()
    return _ROWS


def find(pack, part, fix):
    """The row's value for this pack's part and kind of correction, or None."""
    for r in rows():
        if r['pack'] == pack and r['part'] == part and r['fix'] == fix:
            return r['value']
    return None


def report():
    """Rows per kind of correction, for the import's report (FT-5)."""
    counts = {}
    for r in rows():
        counts[r['fix']] = counts.get(r['fix'], 0) + 1
    return counts


def checksum(path=TABLE):
    """The table's checksum, part of the importer's recipe (FT-6)."""
    import hashlib
    return hashlib.sha256(open(path, 'rb').read()).hexdigest()[:12] if os.path.exists(path) else 'none'
