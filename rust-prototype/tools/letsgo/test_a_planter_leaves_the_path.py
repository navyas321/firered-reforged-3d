"""saffron-blocks-behind (BUG-ea42e471): an empty brick planter of Let's Go stood on the paving west of Silph Co. Its material is a flower bed's, a walking
surface's to the ramp's rules, so the over-walked prop rule never looked at it."""
import area_rules

FM = dict(tiles=['XXXXXXXX', '........', '........', 'XXXXXXXX'], behaviors=[])


def bed(key, material, z0, z1, top, x0=1.6, x1=5.4):
    tri = [(x0, 0.25, z0), (x1, 0.25, z0), (x1, top, z1)]
    return dict(key=key, kind='walk', tris=[(material, tri), (material, [(x0, 0.25, z0), (x1, top, z1), (x0, top, z1)])], bbox=(x0, x1, z0, z1), centre=((x0 + x1) / 2, (z0 + z1) / 2), low=0.25)


def test_a_raised_planter_on_a_walked_cell_goes_and_a_flat_bed_or_a_wall_side_one_stays():
    ground = lambda x, z: 0.25
    parts = [bed('planter', 'flowerbed01_01_area07_2', 0.9, 1.6, 0.42), bed('flat', 'flowerbed01_01_area07', 0.9, 1.6, 0.28),
             bed('beside', 'flowerbed01_01_area07_2', -0.4, 0.4, 0.42), bed('stairs', 'stairs01_01', 0.9, 1.6, 0.42)]
    assert area_rules.raised_beds(parts, FM, ground) == {'planter'}
