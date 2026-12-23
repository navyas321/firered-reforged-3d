"""Let's Go's fog volumes (placement list 28: the purple fog of the Pokemon Tower's floors), as a zone file writes one (`fog`). Pure."""
from .zones import CELL

LIST = 28


def placed(rows, origin):
    """The `fog` of a zone from the rows of its list 28 (source.rows), None where it places none. A floor holds one."""
    row = next((r for r in rows if r and r.get('fog')), None)
    if row is None:
        return None
    f, (x, y, z) = row['fog'], row['at']
    return {'colour': [round(c, 4) for c in f['colour']], 'near': round(f['near'] / CELL, 3), 'far': round(f['far'] / CELL, 3),
            'box': {'at': [round(x / CELL - origin[0], 3), round(y / CELL, 3), round(z / CELL - origin[1], 3)],
                    'half': [round(v / CELL, 3) for v in f['half']]}}
