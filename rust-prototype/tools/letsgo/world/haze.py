"""Let's Go's fog volumes (placement list 28: the purple fog of the Pokemon Tower's floors), as a zone file writes one (`fog`), and the
haze over a whole place that its engine draws with figures in no file (haze.json: read off a frame). Pure."""
import json
import os

from .zones import CELL
from .placing import FOG as LIST, fog as placed      # noqa: F401  (the reading asks placing.py alone)

# A row's figures are read off a Let's Go frame of the place (colour 0..1, near and far in cells from the eye, density 0..1: the most it
# hides, at far); null = not read, no haze. A row taken out switches that place's haze off.
HAZE = os.path.join(os.path.dirname(__file__), 'haze.json')


def rows():
    with open(HAZE, encoding='utf-8') as fh:
        return json.load(fh)['zones']


def zone_fog(own, zone, width, height, table, donor=None):
    """The `fog` of a zone file: Let's Go's own volume `own` where it places one, else the haze row of `zone` over the whole of it, else
    the row of `donor` (the Let's Go zone an added place is dressed from) where that row says `dress`, else None. Ours reaches all it
    hides at its end, so the end is put where the row's density is reached at the row's far."""
    if own:
        return own
    row = table.get(zone)
    if row is None and table.get(donor, {}).get('dress'):
        row = table[donor]
    if not row or any(row.get(k) is None for k in ('colour', 'near', 'far', 'density')):
        return None
    end = row['near'] + (row['far'] - row['near']) / row['density']
    half = [width / 2, 1000.0, height / 2]
    return {'colour': list(row['colour']), 'near': row['near'], 'far': round(end, 3), 'box': {'at': [width / 2, 0.0, height / 2], 'half': half}}
