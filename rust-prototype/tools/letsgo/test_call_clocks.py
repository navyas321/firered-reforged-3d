"""setup-speed (12-21): inside a map's "buildings" and "scenes" steps the log named no cause. A second line per map now says what the heavy calls took."""
import step_clock


def test_a_maps_line_says_what_each_call_took_and_how_often_and_starts_again():
    step_clock.calls_line('x')      # (what an earlier test left)

    @step_clock.tally('convert')
    def convert(n):
        return n * 2

    assert convert(2) == 4 and convert(3) == 6
    line = step_clock.calls_line('route1')
    assert line.startswith('route1: calls (s): convert ') and line.endswith(' (2)'), line
    assert step_clock.calls_line('route2') == 'route2: calls (s): none timed'


def test_the_importer_says_the_line_for_each_map_and_times_the_heavy_calls():
    import inspect

    import gf2glb
    import import_letsgo_field as imp
    import world_fit
    assert 'step_clock.calls_line(mid)' in inspect.getsource(imp)
    for fn in (gf2glb.convert, world_fit._read_triangles, imp.Models.get, imp.join_split_buildings, imp.paired_doors, imp.scene_fits, imp.sevii_ground):
        assert hasattr(fn, '__wrapped__'), fn.__name__
