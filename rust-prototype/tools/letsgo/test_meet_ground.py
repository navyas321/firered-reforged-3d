"""R2 / R3 (receipts 12-06 #7): the ground meets a placed building and no part of one stays below it; a door's recess (R1)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import terrain  # noqa: E402


def box_building(x0, x1, z0, z1, y1=1.0):
    """One building part: a floor (two triangles at y 0) and a wall (a front face), in cells."""
    floor = [((x0, 0.0, z0), (x1, 0.0, z0), (x1, 0.0, z1)), ((x0, 0.0, z0), (x1, 0.0, z1), (x0, 0.0, z1))]
    front = [((x0, 0.0, z1), (x1, 0.0, z1), (x1, y1, z1)), ((x0, 0.0, z1), (x1, y1, z1), (x0, y1, z1))]
    tris = [('bm_comwall01', t) for t in floor + front]
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    return dict(key=(1, 0), kind='building', tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)))


def test_the_ground_meets_a_building_and_nothing_stays_sunk():
    res, w, h = 2, 12, 12
    grid = [[0.5] * (w * res) for _ in range(h * res)]            # the ground stands half a cell above the building's floor
    part = box_building(4.0, 8.0, 3.0, 6.0)
    ground = lambda x, z: terrain.sample_lerp(res, grid, x, z)
    # Before: the building's foundation is under the ground by 0.5: sunk parts, the whole of it.
    assert area_rules.sunk_parts([part], (0, 0), (0, 0), 1.0, 0.0, ground) == [('bm_comwall01', 0.5)]
    changed = area_rules.meet_ground(grid, res, w, h, [part], (0, 0), (0, 0), 1.0, 0.0, [(5, 6), (6, 6)])
    # The samples set down: the foundation (x 4..8, z 3..6 cells: samples 9..17 by 7..12), the apron cells (5, 6) and (6, 6) (samples 10..13 by
    # 12..13), and the ring of samples round them (the ground at a point is read between four samples).
    assert changed == {(i, j) for i in range(8, 19) for j in range(6, 15)}
    # Under the foundation and on the apron the ground is at the floor; far away it is as it was.
    assert grid[int((4.5 + 0.5) * res)][int((5.0 + 0.5) * res)] == 0.0           # inside the plan
    assert grid[int((6.0 + 0.5) * res)][int((5.0 + 0.5) * res)] == 0.0           # the apron cell in front of the door
    assert grid[int((1.0 + 0.5) * res)][int((1.0 + 0.5) * res)] == 0.5           # a cell far off: as it was
    assert grid[int((8.0 + 0.5) * res)][int((5.0 + 0.5) * res)] == 0.5           # a cell past the foundation's edge: nothing else changes
    # After: no part of it is below the ground.
    assert area_rules.sunk_parts([part], (0, 0), (0, 0), 1.0, 0.0, ground) == []


def test_the_ground_a_lifted_building_stands_over_is_raised_to_it_not_left_a_pit():
    # Route 7's Underground Path hut: the sill lift (at most SILL_LIFT_MAX over the door's ground) leaves the walked ground 0.6 under the floor, under the
    # foundation and on the apron: a pit the building stands over. The ground meets it from below too; a drop deeper than the lift is no pit it made.
    res, w, h = 2, 12, 12
    grid = [[-0.6] * (w * res) for _ in range(h * res)]
    part = box_building(4.0, 8.0, 3.0, 6.0)
    deep = (int((6.0 + 0.5) * res), int((3.5 + 0.5) * res))                      # one sample of the foundation over a drop of 1.5
    grid[deep[1]][deep[0]] = -1.5
    area_rules.meet_ground(grid, res, w, h, [part], (0, 0), (0, 0), 1.0, 0.0, [(5, 6), (6, 6)])
    assert grid[int((4.5 + 0.5) * res)][int((5.0 + 0.5) * res)] == 0.0           # under the foundation: at the building's lowest vertex
    assert grid[int((6.0 + 0.5) * res)][int((5.0 + 0.5) * res)] == 0.0           # the apron cell in front of the door: at the floor
    assert grid[deep[1]][deep[0]] == -1.5                                        # a drop deeper than a lift: left as it is
    assert grid[int((1.0 + 0.5) * res)][int((1.0 + 0.5) * res)] == -0.6          # far off: as it was


def test_a_door_set_back_in_its_front_is_a_recess_not_a_depth_of_the_building():
    # A front 1.25 cells before the door's slab (a gate's wings): the recess is that, and 0 for a door that is the front.
    part = box_building(0.0, 4.0, 3.0, 6.0)
    import import_letsgo_field as f
    down = dict(opening='down', bbox=(1.5, 2.5, 4.625, 4.75))
    assert f.door_recess([part], (2.0, 4.75), down) == 1.25
    assert f.door_recess([part], (2.0, 6.0), down) == 0.0
    # Steps lying wholly in front of the door's wall are no wall: the recess is that of the walls.
    steps = box_building(1.0, 3.0, 5.0, 7.0)
    assert f.door_recess([part, steps], (2.0, 4.75), down) == 1.25


def gate_and_house(rows, wall_front, arrow=None):
    """place_building on a map of `rows`, for a building 8 cells wide whose walls stand `wall_front` (z) and whose door slab is at z 4.0."""
    import import_letsgo_field as f
    from test_area_rules import made_map
    fm = made_map(rows)
    wall = box_building(0.0, 8.0, 1.0, wall_front)
    door = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node='door', parts=[(1, 0)], kind='gate')
    rec = dict(doors=[door], name='m')
    parts = staticmethod(lambda r, trees=True: [wall])
    # (Models.boxes: building_of reads the boxes of the parts; Models.lighten: building_parts lets go a model it read only for its buildings)
    models = type('M', (), {'aparts': parts, 'boxes': parts, 'lighten': staticmethod(lambda r: None)})()
    entry = dict(at=(3.5, 4.0), kind='gate', map='m', cells=[(3, 4), (4, 4)])
    if arrow:
        entry['arrow'] = arrow
    return f.place_building(models, [(rec, door, 'own')], entry, fm, lambda x, z: 0.0), door, entry


def test_a_gate_in_firered_s_alcove_stands_a_row_back_by_the_front_of_its_walls():
    # R1 (reviewer-2 on #685): Route 2's gate: FireRed's door cells have a walkable cell each side (an alcove a row deep): the FRONT of the walls
    # stands on the alcove's far edge, one row in from the entry's face, and the door stands back inside the walls by the model's own recess.
    import world_fit
    pl, door, entry = gate_and_house(['XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', '........', '........', '........', '........'], 4.5)
    assert pl is not None and pl['cells'] == []
    assert pl['src'] == (world_fit.door_face(door)[0], world_fit.door_face(door)[1] + 0.5)
    assert pl['dst'] == (world_fit.tile_face(entry['at'], 'down')[0], world_fit.tile_face(entry['at'], 'down')[1] - 1)


def test_an_arrow_warp_entry_does_not_count_its_own_row_twice_in_the_alcove():
    # The merge of #848 (entry_face) with R1: an arrow warp's face is already past the warp cell, the alcove's first row; R1 must not move it again.
    import world_fit
    rows = ['XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', '........', '........', '........', '........']
    pl, door, entry = gate_and_house(rows, 4.5, arrow='up')      # the arrow points up, into the building north of the door
    assert pl is not None
    assert world_fit.entry_face(entry, 'down') == (3.5, 3.5)
    assert pl['dst'] == (3.5, 3.5)      # 2.5 when the warp row is counted twice
    pl, door, entry = gate_and_house(rows, 4.5, arrow='down')      # an arrow pointing away from the building moves nothing by itself
    assert pl['dst'] == (world_fit.tile_face(entry['at'], 'down')[0], world_fit.tile_face(entry['at'], 'down')[1] - 1)


def test_a_house_door_set_in_its_frame_moves_back_by_its_recess_only_never_a_whole_cell():
    # R1 (the Opus read on #685: "any recess moves a full cell"): a door with walls beside it in FireRed (no alcove) is placed with the front of
    # the walls on the entry's own face: the building goes back by the model's recess (a quarter cell here), not by a cell.
    import world_fit
    import import_letsgo_field as f
    from test_area_rules import made_map
    rows = ['XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XX....XX', '........', '........', '........']
    pl, door, entry = gate_and_house(rows, 4.25)
    assert f.alcove_depth(made_map(rows), entry['cells'], 'down') == 1      # (3, 4) and (4, 4) have (2, 4) and (5, 4) beside them: walkable
    rows = ['XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXX..XXX', '........', '........', '........']
    assert f.alcove_depth(made_map(rows), entry['cells'], 'down') == 0
    pl, door, entry = gate_and_house(rows, 4.25)
    assert pl is not None
    assert pl['src'] == (world_fit.door_face(door)[0], world_fit.door_face(door)[1] + 0.25)
    assert pl['dst'] == world_fit.tile_face(entry['at'], 'down')


def test_a_door_facing_away_from_firered_s_building_stands_in_no_alcove():
    # R1 (12-08 census): the alcove is in front of FireRed's building. The same entry (row 4, the building north of it) for a door facing down
    # (out of the building) is in an alcove a row deep; for a door facing up (away from the building, onto the open rows south) it is in none,
    # though the cells beside the entry are walkable for every row to the map's edge.
    import import_letsgo_field as f
    from test_area_rules import made_map
    rows = ['XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XX....XX', '........', '........', '........']
    cells = [(3, 4), (4, 4)]
    assert f.alcove_depth(made_map(rows), cells, 'down') == 1
    assert f.alcove_depth(made_map(rows), cells, 'up') == 0
    # A door whose cells in front lead off the map has no building there either.
    assert f.alcove_depth(made_map(rows), [(3, 7), (4, 7)], 'up') == 0


def test_a_wall_s_plan_edge_takes_every_sample_square_it_touches():
    # R2: the edge walk is exact: a line that clips a square's corner takes it, one through a corner takes the four squares there.
    import area_rules
    # res 1: square i spans x from i - 0.5 to i + 0.5. From (0, 0) to (2, 0.75): it rises into row 1 past x 0.67, so squares (0,0) (1,0) (1,1) (2,1).
    assert area_rules.edge_samples((0.0, 0.0), (2.0, 0.75), 1) == {(0, 0), (1, 0), (1, 1), (2, 1)}
    # Through the corner (0.5, 0.5) on a diagonal: the two squares beside the corner too.
    assert area_rules.edge_samples((0.0, 0.0), (1.0, 1.0), 1) == {(0, 0), (1, 0), (0, 1), (1, 1)}
    # Backwards, and a point: the same squares, and its own.
    assert area_rules.edge_samples((2.0, 0.75), (0.0, 0.0), 1) == {(0, 0), (1, 0), (1, 1), (2, 1)}
    assert area_rules.edge_samples((0.25, 0.25), (0.25, 0.25), 2) == {(1, 1)}


def test_a_vertex_on_ground_set_to_its_own_height_is_not_below_it():
    # R3: the census reads the ground with terrain.sample_lerp: equal samples give their own value exactly, whatever the point between them.
    import terrain
    y = 0.1 + 0.2                      # a height with no short binary form
    grid = [[y] * 4 for _ in range(4)]
    for x, z in ((0.3, 0.7), (0.123, 0.987), (1.0 / 3.0, 2.0 / 3.0)):
        assert terrain.sample_lerp(2, grid, x, z) == y


def test_a_canopy_over_the_door_is_no_wall_for_the_recess():
    import import_letsgo_field as f
    wall = box_building(0.0, 4.0, 3.0, 6.0)
    # a canopy in front of the door: a part that hangs 1 cell above the floor and reaches half a cell further out than the wall
    canopy = dict(key=(2, 0), kind='building', tris=[('bm_comroof01', [(1.0, 1.0, 5.0), (3.0, 1.0, 5.0), (3.0, 1.2, 6.5)])], bbox=(1.0, 3.0, 5.0, 6.5))
    down = dict(opening='down', bbox=(1.5, 2.5, 5.9, 6.0))
    assert f.door_recess([wall, canopy], (2.0, 6.0), down) == f.door_recess([wall], (2.0, 6.0), down) == 0.0


def test_the_cell_in_front_of_a_door_stands_within_a_step_of_the_door_and_of_its_street():
    # Cerulean's burgled house: the floor half a tile over the street, the ground under it and before it lower (BUG-028f73a1)
    res, w, h = 2, 12, 12
    part = box_building(3, 7, 3, 5)
    grid = [[-0.5] * (w * res) for _ in range(h * res)]
    area_rules.meet_ground(grid, res, w, h, [part], (0, 0), (0, 0), 1.0, 0.0, [(5, 5), (5, 6)], front=[(5, 6)], beside=[(4, 6), (6, 6), (5, 7)])
    front = grid[int((6.0 + 0.5) * res)][int((5.0 + 0.5) * res)]
    assert 0.0 - front <= area_rules.DOOR_STEP + 1e-9, front          # the door's foot and the cell before it
    assert front - -0.5 <= area_rules.DOOR_STEP + 1e-9, front         # the cell before the door and the street
