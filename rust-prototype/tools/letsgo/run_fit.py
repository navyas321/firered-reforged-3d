"""Family R (design-repeat-faults-1222): which piece stands on one RUN of a kind's cells. One function, one bound: the room's own piece where it fits that run at
0.5 to 1.5 on each axis and is a closed shape; else the kind's class maker, made to the run's size."""
import import_letsgo_rooms as rooms

LOW, HIGH = 0.5, 1.5

def bar(out, w, d):
    """A counter's bar along the run's longer side, a hand's width less than a cell across."""
    hx, hz = (w / 2, (min(d, 1.0) - 0.1) / 2) if w >= d else ((min(w, 1.0) - 0.1) / 2, d / 2)
    body = [((-hx, 0.0, -hz), (hx, 0.66, hz))]
    top = [((-hx, 0.66, -hz), (hx, 0.70, hz))]
    return rooms._made_parts(out, [("body", (0.66, 0.50, 0.32, 1.0), body), ("top", (0.78, 0.62, 0.40, 1.0), top)])


MAKERS = dict(
    bar=bar,
    cabinet=rooms.machine_piece,
    table=rooms.table_piece,
    flight=rooms.stairs_up_piece,
    box=rooms.block_piece,
)


def choose(cls, run, own, closed):
    """For a run of `run` cells (width, depth): ('own', sx, sz) with the room's own piece (`own`: its width and depth in cells, turned as it is laid; None where the
    room has none) scaled onto the run, or ('made', cls)."""
    if own is not None and closed:
        sx, sz = run[0] / max(own[0], 0.01), run[1] / max(own[1], 0.01)
        if LOW <= sx <= HIGH and LOW <= sz <= HIGH:
            return ('own', sx, sz)
    return ('made', cls)


def make(out, cls, run):
    """The class's made piece sized to the run, written to `out`: the maker's answer."""
    return MAKERS[cls](out, run[0], run[1])
