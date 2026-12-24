"""The cell a door is walked into from. FireRed's ledges are laid in no zone Let's Go has (D-1580): its own col_jump are the only ones there."""


def doorsteps(zone):
    """The cell before each cell of a door walked into one way (`dir`): nothing is stood or laid there, or the door never opens."""
    steps = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}
    return {(x - steps[d["dir"]][0], z - steps[d["dir"]][1]) for d in zone.get("doors", []) if d.get("dir") in steps for x, z in d["cells"]}
