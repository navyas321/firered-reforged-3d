"""For a rule that raises a shut cell at a cliff's foot to the ground above it: the raised cell is the cliff's lip, with the walk
low in front of it. FireRed draws it as cliff; a loose rock on it is wrong (handed by Fixer 3 to Fixer 2)."""
import make_zone


class Pieces:
    made, low = {('dress', 'town'): (dict(wall='tree', edges=dict(b=dict(model='hedge', length=1, top=0))), set())}, {}

    def boulder(self, zone, which, skin=None, small=False):
        return 'pieces/boulder.glb', set(), 1, True

    def piece(self, *a, **k):
        return None


def test_a_cell_raised_to_the_cliff_s_top_takes_no_loose_rock():
    # north row the high walk, then the raised shut cell (rock wall letter) at its height, then the low walk in front
    zone = dict(zone='z', kind='route', cells=['...', '.#.', '...'], walls=['   ', ' r ', '   '],
                heights=[[81, 81, 81], [31, 81, 31], [31, 31, 31]])
    made, _ = make_zone.made_blocked([dict(cell=[1, 1], what='wall')], zone, Pieces(), lambda line: None)
    assert [p['model'] for p in made] == []
