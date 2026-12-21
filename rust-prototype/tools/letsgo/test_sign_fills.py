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
