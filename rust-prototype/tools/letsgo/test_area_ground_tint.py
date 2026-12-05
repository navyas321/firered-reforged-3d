"""0.17.1: the ground colour of an area against the kit grass (world_fit.area_ground_tint)."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import world_fit  # noqa: E402


def test_the_kit_grass_itself_measures_as_one_and_a_redder_ground_as_more_red():
    from PIL import Image
    with tempfile.TemporaryDirectory() as d:
        Image.new('RGB', (4, 4), (60, 160, 40)).save(os.path.join(d, world_fit.KIT_GRASS + '.png'))
        kit = world_fit.picture_mean(os.path.join(d, world_fit.KIT_GRASS + '.png'))
        # ground sums as ground_sums makes them: the kit's own colour over area 10, and the same with the red channel doubled
        same = world_fit.area_ground_tint(([c * 10 for c in kit], 10.0), d)
        red = world_fit.area_ground_tint(([kit[0] * 20, kit[1] * 10, kit[2] * 10], 10.0), d)
        assert all(abs(v - world_fit.LG_GAIN) < 0.01 for v in same), same
        assert red[0] > 1.9 * same[0] and abs(red[1] - same[1]) < 1e-6
        assert world_fit.area_ground_tint(([0, 0, 0], 0.0), d) is None, 'nothing measured: no tint'


def test_only_the_lawn_counts_as_grass():
    import scenery_kinds
    assert scenery_kinds.is_grass('grass01_area04') and scenery_kinds.is_grass('greenblend01')
    assert not any(scenery_kinds.is_grass(n) for n in ('soil01', 'asphalt01', 'tile02', 'cliff01', 'grass_s01', 'block01', ''))
