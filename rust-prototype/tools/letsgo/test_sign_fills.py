"""vp-sign-block (G10): a sign fill is a thing as tall as a post. Let's Go's `signboard01_01_area02` is a stone slab (1.6 wide, 0.6 to 0.8 high, no post, no board: pallet_0.glb
nodes 106/107) and the kit's own signpost (1.51 high) is stood by the game on every FireRed sign cell the map's file does not cover (world_fill.bare_signposts; fit.signs of Viridian
and Route 2 are empty), so a slab taken as the fill stood in the same cell as the post: a post through a white block (Viridian 4, Route 2 1, Route 22 1 and the other 40 maps' fills).
Hand-made things (no game file is read)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules as a  # noqa: E402


def thing(name, width, height):
    """A sign-kind thing: one part, one box's worth of triangles (tiles), `width` across (x), `height` high (y)."""
    tris = [((0., 0., 0.), (width, 0., 0.), (width, height, 0.4)), ((0., 0., 0.), (width, height, 0.4), (0., height, 0.4))]
    return dict(kind='sign', parts=[dict(tris=[(name, t) for t in tris])], centre=(0., 0.), bbox=(0., width, 0., 0.4))


def test_a_sign_fill_needs_the_height_of_a_post():
    slab = thing('signboard01_01_area02', 1.6, 0.79)
    low_slab = thing('signboard01_01_area02', 1.6, 0.58)
    post = thing('bm_signboard03_2_area02_3', 1.7, 1.65)
    pool = a._pool('sign', [('town001_00', [slab, low_slab, post])], [], 0)
    assert [t for _, t in pool] == [post], "only the thing as tall as a post is a sign fill; the stone slabs leave the cell to the kit's post"


def test_other_kinds_are_not_held_to_a_post_s_height():
    fence = dict(thing('roadfence01_com', 3.0, 0.6), kind='fence')
    assert [t for _, t in a._pool('fence', [('town001_00', [fence])], [], 0)] == [fence]


def test_a_sign_cell_takes_the_maps_own_sign_before_another_maps():
    """OWN-SIGN (c): the height of a post is asked only of another model's sign; the map's own route sign (0.86 high) stands on its own cell. No League board is lent."""
    own = thing('bm_signboard01_01', 1.0, 0.86)
    league = thing('bm_signboard05_01', 1.0, 1.41)
    other = thing('bm_signboard03_2_area02_3', 1.7, 1.65)
    road = thing('bm_signboard01_01', 1.0, 0.86)
    assert [t for _, t in a._pool('sign', [('town002_00', [own])], [], 0, own=True)] == [own]
    lent = [t for _, t in a._pool('sign', [('town009_00', [league, other, road])], [], 0)]
    assert lent == [road, other], 'the road sign first, of any height; never a League board'
    fm = dict(tiles=['.....', '..X..', '.....'], cells=[1] * 15, behaviors=[0] * 15, signs=[dict(at=[2, 1])], warps=[], connections=[])
    cover = [[0.0] * 5 for _ in range(3)]
    for t in (own, other):      # as the models' parts are: each with its box and middle
        t['parts'][0].update(bbox=t['bbox'], centre=t['centre'], group=0, first=0, key=(0, 0), path='obj/' + t['parts'][0]['tris'][0][0])
    got = a.fill(fm, cover, [('town002_00', [own])], [], more=lambda: ([('town009_00', [other])], []))
    assert [f['source']['model'] for f in got if f['cell'] == [2, 1]] == ['town002_00'], got


def test_a_cell_the_maps_sign_was_set_on_takes_no_second_one():
    """OWN-SIGN: the piece moved onto its cell holds it before the fill, however little of the cell a small board covers."""
    import import_letsgo_field as imp
    src = open(imp.__file__, encoding='utf-8').read()
    held = src.index("for s in report['signs']:      # OWN-SIGN")
    assert held < src.index("heights['fill'] = area_rules.cave_fill_left(cave, area_rules.fill(")


def test_a_bush_cell_takes_the_made_bush_and_no_rock():
    """V7: a cell FireRed draws a bush on, of no line of bushes (the Safari Zone's), took a boulder of the park; it takes the made bush, as Kanto's do."""
    fm = dict(tiles=['.....', '..X..', '.....'], cells=[1] * 7 + [792] + [1] * 7, behaviors=[0] * 15, signs=[], warps=[], connections=[], bush_metatiles=[792])
    cover = [[0.0] * 5 for _ in range(3)]
    got = a.fill(fm, cover, [], [])
    assert [(f['cell'], f['source']['model'], f['source']['made']) for f in got] == [([2, 1], 'made:hedge:bush', 'hedge')], got


def test_a_speck_of_the_maps_own_model_is_no_sign():
    """fuchsia-pen-placard (BUG-165d6e27): the map's own model held a sign-named sliver (six triangles, a twentieth of a cell: a nail), taken as
    the fill of the placard's cell in the pen's fence, so nothing was seen there. The cell takes a board, from another model where the map's own has none."""
    speck = thing('bm_signboard04_01', 0.04, 0.05)
    speck['parts'][0]['tris'] = [(m, tuple((x, y, z / 100) for x, y, z in tri)) for m, tri in speck['parts'][0]['tris']]      # no depth either
    board = thing('bm_signboard01_01', 1.0, 0.86)
    fm = dict(tiles=['.....', '..X..', '.....'], cells=[1] * 15, behaviors=[0] * 15, signs=[dict(at=[2, 1])], warps=[], connections=[])
    cover = [[0.0] * 5 for _ in range(3)]
    for t in (speck, board):
        t['parts'][0].update(bbox=t['bbox'], centre=t['centre'], group=0, first=0, key=(0, 0), path='obj/' + t['parts'][0]['tris'][0][0])
    got = a.fill(fm, cover, [('town008_00', [speck])], [], more=lambda: ([('town009_00', [board])], []))
    assert [f['source']['model'] for f in got if f['cell'] == [2, 1]] == ['town009_00'], got
