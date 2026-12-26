"""The Mansion by Let's Go's puzzle (D-1971): its own shutters by its statues on its own floors, FireRed's trainers, items, diaries, the
SECRET KEY and our MEW. What the lay must hold, as checks over {floor: walked cells}, its shutters and its statues; proven here on made-up
floors, run over the made floors when the design says how they are laid.

A shutter: (floor, cells, open_when) with `open_when` the switch state in which it stands open. A statue: (floor, cell), pressed from below,
flipping the one state. A door: (floor, cell) -> (floor, cell)."""
import collections

STEPS = ((1, 0), (-1, 0), (0, 1), (0, -1))


def whole_doorway(floor, cells):
    """One straight run of walked cells with no walked cell at either end: a doorway, wall to wall."""
    (x0, y0), (x1, y1) = min(cells), max(cells)
    if x0 != x1 and y0 != y1:
        return False
    ways = [(1, 0), (0, 1)] if len(cells) == 1 else [(1, 0) if y0 == y1 else (0, 1)]      # a single cell may run either way
    for dx, dy in ways:
        run = {(x0 + i * dx, y0 + i * dy) for i in range(max(x1 - x0, y1 - y0) + 1)}
        if run == set(cells) <= floor and (x0 - dx, y0 - dy) not in floor and (x1 + dx, y1 + dy) not in floor:
            return True
    return False


def reached(floors, shutters, statues, doors, start):
    """Every (floor, cell, switch state) walked to from `start` (floor, cell) with the switch at rest."""
    shut = {on: {(f, c) for f, cells, open_when in shutters if open_when != on for c in cells} for on in (False, True)}
    seen = {(start[0], start[1], False)}
    todo = collections.deque(seen)
    while todo:
        floor, (x, y), on = todo.popleft()
        then = [(f, c, on) for f, c in ([doors[floor, (x, y)]] if (floor, (x, y)) in doors else [])]
        then += [(floor, (x + dx, y + dy), on) for dx, dy in STEPS if (x + dx, y + dy) in floors[floor] and (floor, (x + dx, y + dy)) not in shut[on]]
        if (floor, (x, y - 1)) in statues and (floor, (x, y)) not in shut[not on]:
            then.append((floor, (x, y), not on))
        for state in then:
            if state not in seen:
                seen.add(state)
                todo.append(state)
    return seen


def beside(cell):
    return {(cell[0] + dx, cell[1] + dy) for dx, dy in STEPS}


def lost(seen, things):
    """The things (name -> (floor, cell)) no walk comes to stand beside or on."""
    stood = {(f, c) for f, c, _ in seen}
    return sorted(n for n, (f, c) in things.items() if not ({(f, c)} | {(f, b) for b in beside(c)}) & stood)


def stuck(floors, shutters, statues, doors, start, out):
    """The states a walk comes to from which the way out cannot be walked any more."""
    seen = reached(floors, shutters, statues, doors, start)
    bad = []
    for floor, cell, on in sorted(seen):
        flipped = [(f, c, w != on) for f, c, w in shutters]      # the walk starts from this state: seen as a rest state
        if not any((f, c) == out for f, c, _ in reached(floors, flipped, statues, doors, (floor, cell))):
            bad.append((floor, cell, on))
    return bad


# Two made-up floors: 1f's hall is parted by a shutter open only with the switch pressed, the statue stands before it; a stair goes up to 2f,
# whose own shutter (open at rest) is shut by the same press.
FLOORS = {"1f": {(x, 0) for x in range(6)} | {(1, 1)}, "2f": {(x, 0) for x in range(5)} | {(1, 1)}}
SHUTTERS = [("1f", [(2, 0)], True), ("2f", [(3, 0)], False)]
STATUES = {("1f", (1, 0))}
DOORS = {("1f", (5, 0)): ("2f", (0, 0)), ("2f", (0, 0)): ("1f", (5, 0))}
START = ("1f", (0, 0))


def test_a_shutter_is_one_doorway_wall_to_wall():
    floor = {(x, y) for x in range(5) for y in (0, 1)} - {(2, 1)}
    assert whole_doorway(floor, [(2, 0)])
    assert not whole_doorway(floor, [(1, 0)]), "floor goes on beside it"
    assert not whole_doorway({(x, y) for x in range(5) for y in (0, 1)}, [(2, 0)]), "a way round its end"
    assert not whole_doorway(floor, [(2, 0), (3, 1)]), "not straight"


def test_the_key_is_reached_from_the_front_door_and_the_way_out_stays():
    things = {"SECRET_KEY": ("2f", (2, 0)), "MEW": ("2f", (4, 0))}
    seen = reached(FLOORS, SHUTTERS, STATUES, DOORS, START)
    assert lost(seen, {"SECRET_KEY": things["SECRET_KEY"]}) == []
    assert lost(seen, {"MEW": things["MEW"]}) == ["MEW"], "behind 2f's shutter: the press that opens 1f's shuts it"
    assert stuck(FLOORS, SHUTTERS, STATUES, DOORS, START, START) == []


def test_a_statue_on_the_far_side_reaches_mew_and_a_one_way_lay_is_found():
    things = {"MEW": ("2f", (4, 0))}
    seen = reached(FLOORS, SHUTTERS, STATUES | {("2f", (1, 0))}, DOORS, START)
    assert lost(seen, things) == []
    trap = [("1f", [(2, 0)], True), ("2f", [(1, 0)], True)]      # pressed to come up, and nothing up there un-presses
    assert stuck(FLOORS, trap, STATUES, {("1f", (5, 0)): ("2f", (4, 0))}, START, START), "dropped in behind a shutter with no way down"
