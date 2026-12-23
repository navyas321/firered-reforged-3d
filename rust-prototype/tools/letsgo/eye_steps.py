"""The eye step a sleeping Pokemon shows (sleep look): read from the pack's own eye clip.

A Let's Go Pokemon pack (134 of the 151 kinds) holds `eye01`, a material animation over 81 frames: for each eye
material it steps ColorUVTranslateU / ColorUVTranslateV through the eight cells of the eye sheet (two columns by four
rows; the same order in every pack checked: 20 distinct step tables over 134 packs, all stepping 0, 10, 20 ... 70 and
the same cells). The cell at frames 20 to 29 is the lowered, closed lid in every sheet looked at (BULBASAUR, CHARMANDER,
PIKACHU, JIGGLYPUFF, EEVEE ...). A sleeping Pokemon's eyes are moved from the cell they rest at to that one, by the
difference of the two steps, so each eye's own resting cell (EY-4, EY-10) stays the one the difference is added to.
"""
import struct
import anim_names
from gfbmdl import T

CLIP = 'eye01'
# A person's pack (91 of the 106) holds `zz9999_eye01`: it steps the eye material's first layer (L0UVTranslateU / V) down a sheet of whole faces,
# 20 frames a cell: open, half shut, shut (the sheets looked at: tr0001, tr0048), so frame 44 is in the shut cell. U may stand still.
PEOPLE_CLIP = 'zz9999_eye01'
PEOPLE_CLOSED_FRAME = 44
# The frame in the middle of the closed cell's ten frames, and the frame of the first (the resting) cell.
CLOSED_FRAME = 24
REST_FRAME = 0


def _track_at(x, frame):
    """The value of a keyed or fixed float track at `frame` (held from the last key at or before it), or None."""
    kind = x.scalar(1, 'B')
    t = x.table(2)
    if t is None:
        return None
    if kind == 1:
        return t.scalar(0, 'f')
    if kind == 3:
        keys, vals = t.scalars(0, 'H'), t.scalars(1, 'f')
        if not keys or len(keys) != len(vals):
            return None
        held = vals[0]
        for k, v in zip(keys, vals):
            if k <= frame:
                held = v
        return held
    return None


# A person's sheet is laid the same in every pack: the shut face two cells (half the sheet) down. A pack with no eye clip at all (the tuber girl's)
# holds that sheet too, so its eyes shut by the same step.
PEOPLE_STEP = {'eye': (0.0, 0.5)}


def shut_step(step, closed, scale, rest):
    """(dU, dV) from where an eye was written to its shut cell. Along an axis its material lays the sheet more than once
    (`scale`), the game adds the clip's translate before that scale (a reading: only so are the clip's cells one eye's open,
    half shut and shut), so the shut place is (raw + closed) x scale and the model, written at raw x scale + `rest`, is
    closed x scale - rest from it. Along an axis laid once, the clip's own difference `step`."""
    return tuple(round(c * s - r, 4) if s >= 1.5 else d for d, c, s, r in zip(step, closed, scale, rest))


def closed_steps(files, hashes, people=False, absolute=False):
    """{material name: (dU, dV)}: how far each eye material's colour translate moves from its resting step to the closed
    one, in the sheet's own units (before the importer's V flip). Only a material the clip steps (translate keyed) is
    listed; a pack with no eye clip, or eyes painted into the body, gives {}. `absolute`: the closed step itself, the
    translate the clip sets, not how far it is from the resting one (`shut_step`)."""
    indexes = anim_names.file_indexes(files, hashes)
    index, track, closed_frame, keyed = indexes.get(CLIP), 'ColorUVTranslate', CLOSED_FRAME, ('U', 'V')
    if index is None:
        index, track, closed_frame, keyed = indexes.get(PEOPLE_CLIP), 'L0UVTranslate', PEOPLE_CLOSED_FRAME, ('V',)
    if index is None:
        return dict(PEOPLE_STEP) if people else {}
    d = files[index][1]
    try:
        root = T(d, struct.unpack_from('<I', d, 0)[0])
        mats = root.table(2)
        entries = mats.tables(0) if mats else []
        out = {}
        for e in entries:
            name = e.string(0)
            tracks = {x.string(0): x for x in e.tables(2)}
            steps = []
            for axis in ('U', 'V'):
                x = tracks.get(track + axis)
                if x is None and axis not in keyed:
                    steps.append(0.0)
                    continue
                # an axis the clip holds still (type 1) is a step of nothing; with both held, nothing is listed below
                if x is None or (axis in keyed and x.scalar(1, 'B') not in (1, 3)):
                    steps = None
                    break
                rest, closed = _track_at(x, REST_FRAME), _track_at(x, closed_frame)
                if rest is None or closed is None:
                    steps = None
                    break
                steps.append(round(closed if absolute else closed - rest, 4))
            if name and steps and (any(steps) or absolute):
                out[name] = tuple(steps)
        return out
    except MemoryError:
        raise
    except Exception:
        return {}
