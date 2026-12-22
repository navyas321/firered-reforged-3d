"""pewter-key-stop (12-22), the run's second stop: "STOP route2: IndexError: list index out of range". A map on FireRed's own ground is levelled on 8 samples a
cell; its models' holes stay on 4, and the loose-card rule read them with the map's 8. Made-up map, no game files."""
import import_letsgo_field as field


def test_a_models_holes_are_read_at_the_models_own_samples():
    fm = dict(tiles=['..', '..'], behaviors=[[0, 0], [0, 0]])
    holes = [[False] * 8 for _ in range(8)]
    holes[0][7] = True      # the model has no ground under the cell (1, 0)'s last quarter of its first row
    got = field.bare_card_squares(fm, [dict(res=4, holes=holes)], 8)
    assert sorted(got) == [(x / 8 - 0.5, (x + 1) / 8 - 0.5, z / 8 - 0.5, (z + 1) / 8 - 0.5) for x in (14, 15) for z in (0, 1)]
