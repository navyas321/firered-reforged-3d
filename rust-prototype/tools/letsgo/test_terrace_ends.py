"""ember-spa-rim (BUG-380da43a): thin light lines stood in a terraced wall between two cells that step out by different measures, and Ember Spa's hot
spring had no rim. Made-up cave: two wall cells over a spring cell and a floor cell."""
import stand_in

FM = dict(tiles=['XX', '..'], behaviors=[8, 8, 40, 0])
LOOKS = dict(wall_height=2.0, band_height=0.66)


def made():
    return stand_in.terraced_faces(FM, lambda x, z: 0.0, dict(LOOKS), lambda x, z: z == 0)


def faces_on(quads, x):
    return [q for q in quads if all(abs(p[0] - x) < 1e-9 for p in q)]


def test_both_ends_of_every_band_that_steps_out_are_closed():
    m = made()
    for kind in ('wall', 'wall2'):
        for q in m[kind]:
            z = q[0][2]
            if len({round(p[2], 6) for p in q}) != 1 or z <= 0.5 + 1e-9:
                continue      # not a band's front, or one that does not step out
            for x in (q[0][0], q[1][0]):
                ys = {round(p[1], 6) for p in q}
                assert any({round(p[1], 6) for p in c} == ys and abs(max(p[2] for p in c) - z) < 1e-9 and abs(min(p[2] for p in c) - 0.5) < 1e-9 for c in faces_on(m[kind], x)), (x, z, ys)


def test_a_hot_spring_has_a_rim_along_its_walls_and_a_floor_cell_has_none():
    m = made()
    rim = [q for q in m['ledge'] if all(abs(p[1] - stand_in.SPRING_RIM_UP) < 1e-9 for p in q)]
    assert len(rim) == 1 and {round(p[0], 6) for p in rim[0]} == {-0.5, 0.5} and max(p[2] for p in rim[0]) == 0.5 + stand_in.SPRING_RIM_OUT
