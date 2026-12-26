"""Let's Go's shutters that no gate wears are not stood."""
import json

import make_zone


def test_a_shutter_the_layer_names_as_lifted_is_no_piece(tmp_path):
    """A shutter of Let's Go's that no gate wears stands open for good: the layer names it and it is not stood."""
    class Pieces:
        def piece(self, name, parts=None, opens=False):
            return 'pieces/a.glb', set(), []

    spot = lambda i, cell: dict(id='z:object:%d' % i, model='t009r02_door01.gfbmdl', cell=cell, at=[cell[0] + 0.5, 0, cell[1] + 0.5])
    zone = dict(zone='z', cells=['......'], spots=[spot(0, [1, 0]), spot(1, [3, 0])])
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text(json.dumps(dict(firered='pokemon_mansion_1f', cells={}, lifted=['z:object:1'])))
    rows, _ = make_zone.place(zone, Pieces(), None, idle=make_zone.idle(str(tmp_path), zone, {}))
    assert [r['at'][0] for r in rows] == [1.5]
