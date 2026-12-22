"""The made flight going down (N5: a room whose model has no flight takes the maker, never another room's): treads sinking into the floor between dark sides, a rail
over each. Made-up cells, no game file."""
import import_letsgo_rooms as rooms
import world_fit


def test_the_made_flight_down_sinks_into_its_cells_between_dark_sides(tmp_path):
    out = str(tmp_path / 'down.glb')
    assert rooms.MAKERS['stairs_down'] is rooms.stairs_down_piece and 'stairs_down' in rooms.COLOURED
    rooms.stairs_down_piece(out, 1.0, 2.0)
    tris = world_fit.glb_triangles(out, materials=True)
    pts = {m: [v for _, mat, t in tris if mat == m for v in t] for m in {mat for _, mat, _ in tris}}
    assert set(pts) == {'treads', 'sides', 'rails'}, sorted(pts)
    every = [v for vs in pts.values() for v in vs]
    assert max(abs(v[0]) for v in every) <= 0.5 + 1e-6 and max(abs(v[2]) for v in every) <= 1.0 + 1e-6, 'inside its cells'
    assert max(v[1] for v in pts['treads']) < 0 and min(v[1] for v in pts['treads']) <= -1.9, 'every tread under the floor'
    assert max(v[1] for v in pts['sides']) <= 1e-6 and 0.4 < max(v[1] for v in pts['rails']) < 1.0
    front = [v[1] for v in pts['treads'] if v[2] > 0.7]
    back = [v[1] for v in pts['treads'] if v[2] < -0.7]
    assert min(front) > max(back), 'it goes down away from where one steps on'
