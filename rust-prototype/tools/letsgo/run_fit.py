"""Family R (design-repeat-faults-1222): which piece stands on one RUN of a kind's cells. One function, one bound: the room's own piece where it fits that run at
0.5 to 1.5 on each axis and is a closed shape; else the kind's class maker, made to the run's size."""
import os

LOW, HIGH = 0.5, 1.5

def bar(out, w, d):
    """A counter's bar along the run's longer side, a hand's width less than a cell across."""
    hx, hz = (w / 2, (min(d, 1.0) - 0.1) / 2) if w >= d else ((min(w, 1.0) - 0.1) / 2, d / 2)
    import import_letsgo_rooms as rooms      # here, not at the top: that module imports this one
    body = [((-hx, 0.0, -hz), (hx, 0.66, hz))]
    top = [((-hx, 0.66, -hz), (hx, 0.70, hz))]
    return rooms._made_parts(out, [("body", (0.66, 0.50, 0.32, 1.0), body), ("top", (0.78, 0.62, 0.40, 1.0), top)])


# class -> the importer's maker by name (None: `bar`, here)
MAKERS = dict(bar=None, cabinet='cabinet_piece', table='table_piece', flight='stairs_up_piece', box='block_piece')


def choose(cls, run, own, closed):
    """For a run of `run` cells (width, depth): ('own', sx, sz) with the room's own piece (`own`: its width and depth in cells, turned as it is laid; None where the
    room has none) scaled onto the run, or ('made', cls)."""
    if own is not None and closed:
        sx, sz = run[0] / max(own[0], 0.01), run[1] / max(own[1], 0.01)
        if LOW <= sx <= HIGH and LOW <= sz <= HIGH:
            return ('own', sx, sz)
    return ('made', cls)


def fits(own, run):
    """Whether a piece of `own` (width, depth in cells, as laid) stands on `run` today: the importer's own bound (`squeeze`: never stretched, not squeezed past a
    half, at least half the cells covered), or inside 0.5 to 1.5 on each axis."""
    w, d = own
    sx, sz = min(1.0, run[0] / max(w, 0.01)), min(1.0, run[1] / max(d, 0.01))
    return (min(sx, sz) >= LOW and (w * sx) * (d * sz) >= 0.5 * run[0] * run[1]) or choose(None, run, own, True)[0] == 'own'


def over_runs(item, runs, maker, dest, stem):
    """One choice for each run of a kind, in the manifest's `fitted` as the game reads it: the run the kind's piece `item` fits keeps it, every other run takes the
    kind's maker, made to its size. A piece no run takes is removed. Returns the runs made."""
    own = (item['size'][0], item['size'][2])
    source = os.path.join(dest, os.path.basename(item['path']))
    fitted, made = [], []
    for run in runs:
        if fits(own, run):
            fitted.append(dict(want=[round(run[0], 3), round(run[1], 3)], path=item['path'], size=item['size']))
            continue
        file = f'{stem}_run_{round(run[0] * 100)}x{round(run[1] * 100)}.glb'
        size, _ = maker(os.path.join(dest, file), run[0], run[1])
        fitted.append(dict(want=[round(run[0], 3), round(run[1], 3)], path='letsgo/rooms/' + file, size=size))
        made.append(run)
    if not made:
        return made
    if len(made) == len(runs):
        os.remove(source)
        item['source'] = 'made:runs (no piece fits a run of it)'
        for key in ('tops', 'base_back'):
            item.pop(key, None)
    item.update(path=fitted[0]['path'], size=fitted[0]['size'], fitted=fitted)
    keep = next((f for f, r in zip(fitted, runs) if r not in made), None)
    if keep:
        item.update(path=keep['path'], size=keep['size'])
    return made


def changed_rooms(plans, rooms_manifest, kinds, released):
    """The rooms an import with this choice draws differently from the manifest `rooms_manifest` (rooms.json of the last import): not released, and holding a piece
    of furniture the manifest names `unbound` (no one piece fits its runs: the game dropped or shrank it), or a plain made case whose kind has a maker of its own now.
    In the plans' order."""
    import import_letsgo_rooms as rooms
    out = []
    for name in plans:
        if name in released:
            continue
        for kind, item in rooms_manifest.get(name, {}).get('pieces', {}).items():
            if kinds.get(kind, {}).get('class') != 'piece' or item.get('joins') or item.get('whole') or item.get('scene') or kind == 'counter':
                continue
            if 'unbound' in item or (item.get('source') == 'made:block' and (rooms.made_how_for(kind) or 'block') != 'block'):
                out.append(name)
                break
    return out


def make(out, cls, run):
    """The class's made piece sized to the run, written to `out`: the maker's answer."""
    if MAKERS[cls] is None:
        return bar(out, run[0], run[1])
    import import_letsgo_rooms as rooms
    return getattr(rooms, MAKERS[cls])(out, run[0], run[1])
