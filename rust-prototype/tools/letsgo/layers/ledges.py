"""The cell a door is walked into from. FireRed's ledges are laid in no zone Let's Go has (D-1580): its own col_jump are the only ones there."""


MARKS = {"south": "v", "north": "^", "east": ">", "west": "<"}


def marked(rows, asked):
    """A zone's cell rows with each asked ledge ({"cell", "way"}) on it, where the ground is flat (the maker marks the same, make_zone.ledged)."""
    rows = [list(row) for row in rows]
    for a in asked:
        x, z = a["cell"]
        if 0 <= z < len(rows) and 0 <= x < len(rows[z]) and rows[z][x] == ".":
            rows[z][x] = MARKS[a["way"]]
    return ["".join(row) for row in rows]


def doorsteps(zone):
    """The cell before each cell of a door walked into one way (`dir`): nothing is stood or laid there, or the door never opens."""
    steps = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}
    return {(x - steps[d["dir"]][0], z - steps[d["dir"]][1]) for d in zone.get("doors", []) if d.get("dir") in steps for x, z in d["cells"]}
