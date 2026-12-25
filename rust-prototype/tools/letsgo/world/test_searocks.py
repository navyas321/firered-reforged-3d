from world import searocks


def test_a_rock_out_of_the_water_marks_its_cell_and_nothing_else():
    water = [[True, True, False]]
    heights = [[0, 0, 0]]
    tall = ('searock02_com', ((0.3, 0.9, 0.3), (0.6, 0.9, 0.4), (0.5, 0.9, 0.6)))
    sunk = ('searock02_com', ((1.3, 0.0, 0.3), (1.6, 0.0, 0.4), (1.5, 0.0, 0.6)))
    other = ('cliff', ((1.3, 0.9, 0.3), (1.6, 0.9, 0.4), (1.5, 0.9, 0.6)))
    on_land = ('searock02_com', ((2.3, 0.9, 0.3), (2.6, 0.9, 0.4), (2.5, 0.9, 0.6)))
    assert searocks.cells([tall, sunk, other, on_land], water, heights) == [[0, 0]]
