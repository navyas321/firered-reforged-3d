"""GATE-SLIDE-1221: the entry's own building, whose walls (not a deck in front of its door) stand on a cell one walks on at every scale, slides back along its
door's axis, kept at its entry and off the buildings placed; first as before (a deck), then whatever parts it is. The scale comes first: a building that
fits by a smaller scale is placed as it was. Made maps and parts, no game file (Route 12's gate, whose walls cover the three cells of its way out at every
scale from 1.0 to 0.75, is this shape)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp
from test_area_rules import made_map
from test_meet_ground import box_building

# FireRed blocks rows 0..3; row 4 and below are open. The entry (a door in the building's front) is (3, 4) and (4, 4); the building's front stands at z 4.5.
ROWS = ['XXXXXXXXX', 'XXXXXXXXX', 'XXXXXXXXX', 'XXXXXXXXX', '.........', '.........', '.........', '.........', '.........', '.........']


def solid(key, x0, x1, z0, z1, top, y0=0.0):
    """A box: a wall in every quarter of a cell across it (as test_pinned_cut's strip), with its top face."""
    quad = lambda y: [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]
    face = []
    for i in range(int(round((z1 - z0) / 0.25))):
        zm = z0 + 0.125 + 0.25 * i
        face += [((x0, y0, zm), (x1, y0, zm), (x1, top, zm)), ((x0, y0, zm), (x1, top, zm), (x0, top, zm))]
    tris = [('bldg_pc_wall01_com', t) for t in quad(y0) + quad(top) + face]
    return dict(key=key, kind='building', tris=tris, bbox=(x0, x1, z0, z1))


def place(wing_z1=5.6, pinned=True, taken=(), roof=True, wing_x=(5.0, 8.0), second=False, wing_top=2.0):
    """A wall x 0..8 z 1..4.5 with its door at the front, a jetty beside the door (it hangs 0.2 over the floor, so the walls' front is not its end) that starts inside the walls (z 3.0, so it is no deck in front of the door)
    and stands out to `wing_z1` over the open rows, and a roof over the whole depth (it holds the building at its entry once slid)."""
    fm = made_map(ROWS)
    door = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node='door', parts=[(1, 0)], kind='gate')
    rec = dict(doors=[door], name='own')
    parts = [box_building(0.0, 8.0, 1.0, 4.5), solid((2, 0), wing_x[0], wing_x[1], 3.0, wing_z1, wing_top, y0=0.2)]
    if roof:
        parts.append(solid((3, 0), 0.0, 8.0, 1.0, 6.5, 2.8, y0=2.8))

    class Models:
        def aparts(self, r, trees=True):
            return parts
        boxes = aparts

        def lighten(self, r):
            pass
    entry = dict(at=(3.5, 4.0), kind='gate', map='m', cells=[(3, 4), (4, 4)])
    lines = []
    if second:
        return imp.second_copy(Models(), [(rec, door, 'own')], entry, fm, lambda x, z: 0.0, taken=taken, pinned=pinned), lines
    chosen = imp.place_building(Models(), [(rec, door, 'own')], entry, fm, lambda x, z: 0.0, log=lines.append, pinned=pinned, taken=taken)
    return chosen, lines


def test_walls_on_the_way_out_at_every_scale_slide_the_own_building_back_and_it_stays_at_its_entry():
    chosen, lines = place()
    assert chosen is not None and chosen['cells'] == [], lines
    slid = 3.5 - chosen['dst'][1]      # the entry face less the alcove's row is z 3.5
    assert 0 < slid <= imp.SLIDE_MAX and abs(slid * 4 - round(slid * 4)) < 1e-9, slid
    assert chosen['scale'] == 1.0, 'the largest scale that clears with a slide: the slide comes after the scales, the scale is not given up for it'
    assert any('GATE-SLIDE' in l for l in lines), lines


def test_a_building_that_fits_by_a_smaller_scale_is_placed_by_that_scale_not_slid():
    # a wing under head height: its top counts at every scale, whatever the clearance, so the smaller scale truly clears it (a wing 2.0 high passed only while
    # its top, scaled to 1.5, counted as overhead, and the building then slid for RED's body all the same)
    chosen, lines = place(wing_z1=4.85, wing_top=1.4)
    assert chosen is not None and chosen['cells'] == [] and chosen['scale'] < 1.0, (chosen and chosen['scale'], lines)
    assert not any('slid' in l for l in lines), lines


def test_the_slide_never_takes_the_building_off_its_entry():
    chosen, lines = place(roof=False)      # without the roof the slid walls no longer stand at the entry's cells (3, 4), (4, 4): a stand-in as before
    assert chosen is None, (chosen and chosen['dst'], lines)


def test_the_slide_never_covers_a_cell_of_a_building_already_placed():
    chosen, lines = place(taken={(x, 2) for x in range(0, 8)})      # another building stands on row 2: every slide that clears would put the walls over it
    assert chosen is None, (chosen and chosen['dst'], lines)


def test_a_second_copy_of_the_own_building_stands_at_an_entry_its_first_copy_stops_short_of():
    chosen, _ = place(second=True)      # Route 12's gate: one model gate, two doors, two warps; the first copy stands at the other warp
    assert chosen is not None and chosen['cells'] == [] and chosen['dst'][1] < 3.5, chosen and chosen['dst']
    assert place(second=True, taken={(x, 2) for x in range(8)})[0] is None, 'never over a building placed'
    assert place(second=True, roof=False)[0] is None, 'never off its entry'


def test_slide_back_front_only_still_refuses_what_is_not_a_deck():
    fm = made_map(ROWS)
    door = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node='door')
    parts = [box_building(0.0, 8.0, 1.0, 4.5), solid((2, 0), 5.0, 8.0, 3.0, 5.6, 2.0, y0=0.2)]
    keep = {p['key'] for p in parts}
    src, dst = (4.0, 4.5), (3.5, 3.5)
    assert imp.slide_back(parts, keep, src, dst, 1.0, lambda x, z: 0.0, fm, [(3, 4), (4, 4)], door, walked_only=True) is None
    assert imp.slide_back(parts, keep, src, dst, 1.0, lambda x, z: 0.0, fm, [(3, 4), (4, 4)], door, walked_only=True, front_only=False) is not None


def test_place_entry_binds_second_for_every_entry_not_only_where_a_door_stops_short():
    """place_entry (nested in import_map, so no test can call it alone) read `second` for every entry that is not a join but assigned it only in the
    branch where a door's building stops short of it: UnboundLocalError on a plain entry. The name must be bound by a statement of the function's own
    top level (not inside an if) before its first read."""
    import ast
    tree = ast.parse(open(imp.__file__, encoding='utf-8').read())
    fn = next(n for n in ast.walk(tree) if isinstance(n, ast.FunctionDef) and n.name == 'place_entry')
    bound_at = [st.lineno for st in fn.body if isinstance(st, ast.Assign) and any(isinstance(t, ast.Name) and t.id == 'second' or
                (isinstance(t, ast.Tuple) and any(isinstance(e, ast.Name) and e.id == 'second' for e in t.elts)) for t in st.targets)]
    read_at = [n.lineno for n in ast.walk(fn) if isinstance(n, ast.Name) and n.id == 'second' and isinstance(n.ctx, ast.Load)]
    assert read_at, 'place_entry no longer reads second'
    assert bound_at and min(bound_at) < min(read_at), f'second is read at {min(read_at)} but bound at the top level at {bound_at}'


def test_a_candidates_fences_are_judged_once_per_scale(monkeypatch):
    # setup-speed: the plain scales, the pinned fits and the slide each asked the same fences of the same building again (one measure per fence part and scale)
    calls = []
    real = imp.fence_off

    def counted(parts, keep, src, dst, k, *a, **kw):
        calls.append(k)
        return real(parts, keep, src, dst, k, *a, **kw)
    monkeypatch.setattr(imp, 'fence_off', counted)
    chosen, lines = place()      # no scale clears: every scale is tried plain, pinned and by the slide
    assert chosen is not None and any('GATE-SLIDE' in line for line in lines), lines
    assert len(calls) == len(set(calls)), sorted(calls)


def test_the_bounds_stand_in_is_sampled_only_as_far_as_it_can_still_win_and_the_pick_is_the_same(monkeypatch):
    # setup-speed: next/0.17.0's rule (base) sampled every stand-in whole at all 42 placements, twice (R-15's lift and R-15a's)
    def run(early):
        asked = []
        real = imp.area_rules.placed_cells

        def seen(*a, **kw):
            asked.append(imp.area_rules._FIRST_ONLY)
            return real(*a, **kw)
        monkeypatch.setattr(imp.area_rules, 'placed_cells', seen)
        if not early:
            monkeypatch.setattr(imp.area_rules, 'first_only', lambda on=True: __import__('contextlib').nullcontext())
        fm = made_map(ROWS)
        door = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node='door', parts=[(1, 0)], kind='gate')
        parts = [box_building(0.0, 8.0, 1.0, 4.5), solid((2, 0), 5.0, 8.0, 3.0, 5.6, 2.0, y0=0.2)]

        class Models:
            def aparts(self, r, trees=True):
                return parts
            boxes = aparts

            def lighten(self, r):
                pass
        entry = dict(at=(3.5, 4.0), kind='gate', map='m', cells=[(3, 4), (4, 4)])
        got = imp._place_building(Models(), [(dict(doors=[door], name='other'), door)], entry, fm, lambda x, z: 0.0, log=lambda *a: None, pinned=True, base=True)
        monkeypatch.undo()
        return (got and (got['scale'], got.get('axis'), got['cells'], sorted(got['keep']))), asked
    fast, asked = run(True)
    slow, _ = run(False)
    assert fast == slow and fast is not None, (fast, slow)
    assert any(asked), asked
