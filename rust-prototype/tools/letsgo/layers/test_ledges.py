"""FireRed's ledges on a zone whose ground has none there (made-up places)."""
import anchors
import ledges

ROOM = {(x, z) for x in range(8) for z in range(8)}


def fr(cells):
    out = anchors.Ledges()
    out.update({c: (0, 1) for c in cells})
    return out


def test_a_ledge_of_firered_s_lies_beside_the_thing_it_lay_beside():
    got, refused = ledges.lay(fr({(2, 4), (3, 4), (4, 4)}), [((3, 2), (4, 2))], ROOM, {}, (0, 0), [(4, 2)])
    assert got == {(3, 4): (0, 1), (4, 4): (0, 1), (5, 4): (0, 1)} and refused == 0


def test_a_ledge_that_would_shut_a_thing_away_or_stand_in_a_wall_or_double_the_zone_s_own_is_not_laid():
    across = fr({(x, 4) for x in range(8)})
    assert ledges.lay(across, [((0, 0), (0, 0))], ROOM, {}, (0, 0), [(4, 6)]) == ({}, 1), "no way back up"
    short = fr({(x, 4) for x in range(7)})
    assert ledges.lay(short, [((0, 0), (0, 0))], ROOM, {}, (0, 0), [(4, 6)]) == ({(x, 4): (0, 1) for x in range(7)}, 0), "a way round"
    assert ledges.lay(across, [((0, 0), (0, 0))], ROOM, {}, (0, 7), [(4, 1)]) == ({}, 1), "from below, nothing above would be reached"
    assert ledges.lay(across, [((0, 0), (0, 0))], ROOM - {(4, 4)}, {}, (0, 0), []) == ({}, 1), "a cell of it is a wall"
    assert ledges.lay(across, [((0, 0), (0, 0))], ROOM, {(4, 2): (0, 1)}, (0, 0), []) == ({}, 0), "Let's Go has its own there"
