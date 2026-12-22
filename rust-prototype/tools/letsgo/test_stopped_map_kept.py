"""A map of an update whose part stopped stays as it was: its files were cleared before the parts, and its scenery.json entry went on naming them."""
import import_letsgo_field as field


def test_a_stopped_maps_files_are_put_back(tmp_path):
    out, held = tmp_path / 'out', tmp_path / 'held'
    out.mkdir()
    for name in ('route21_north_0.glb', 'route21_north_water.glb', 'route21_north_height.json', 'viridian_0.glb'):
        (out / name).write_text('old ' + name)
    field.hold_maps(str(out), str(held), ['route21_north', 'viridian'])
    field.clear_maps(str(out), ['route21_north', 'viridian'])
    (out / 'route21_north_0.glb').write_text('half made')
    (out / 'route21_north_bank.glb').write_text('half made')
    (out / 'viridian_0.glb').write_text('made')
    field.put_back_stopped(str(out), str(held), ['route21_north'])
    got = {p.name: p.read_text() for p in out.iterdir()}
    assert got == {'route21_north_0.glb': 'old route21_north_0.glb', 'route21_north_water.glb': 'old route21_north_water.glb',
                   'route21_north_height.json': 'old route21_north_height.json', 'viridian_0.glb': 'made'}
