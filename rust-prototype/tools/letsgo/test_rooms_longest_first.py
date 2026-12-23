"""Design Setup order 3.2: the rooms were handed out in rooms.json's order, so a long one could start late and end the stage alone. They go
to the workers longest first, by a size nothing has to measure: the cells of FireRed's plan times the things that stand in it."""
import import_letsgo_rooms as rooms
import par


def plan(source, *tiles):
    return dict(source=source, tiles=list(tiles))


MAPS = [plan('Small', '...', '...'), plan('Gym', 'X.X.', 'XXXX', '....'), plan('Hall', '........', '........', '........', '........')]


def test_the_rooms_go_out_longest_first_and_come_back_in_their_own_order():
    rows = [dict(map='Small'), dict(map='Hall'), dict(map='NoPlan'), dict(map='Gym')]
    handed = []
    got = par.run_ordered(lambda row: row['map'], rows, n=1, started=lambda i, row: handed.append(row['map']), longest_first=rooms.longest_rooms_first(MAPS))
    assert handed == ['Gym', 'Hall', 'Small', 'NoPlan'], 'the gym: 12 cells and 6 things; the hall: 32 cells and none'
    assert got == ['Small', 'Hall', 'NoPlan', 'Gym']
