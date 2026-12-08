import ground_pick


def test_a_map_whose_floor_cells_all_carry_a_behaviour_gets_a_pictured_tile_not_the_void():
    # The Pokemon Tower: the void (641) is the most common cell and blocked, drawn nothing; the floor (642) is walkable with behaviour 8.
    cells = [641 | (1 << 10)] * 5 + [642] * 3 + [644] * 1
    behaviors = [0] * 5 + [8] * 4
    drawn = {641: False, 642: True, 644: True}
    assert ground_pick.counter(cells, behaviors, drawn).most_common(1)[0][0] == 642


def test_plain_walkable_cells_still_win_where_there_are_some():
    cells = [10] * 2 + [11] * 5
    behaviors = [0, 0] + [8] * 5
    assert ground_pick.counter(cells, behaviors, {10: True, 11: True}).most_common(1)[0][0] == 10
