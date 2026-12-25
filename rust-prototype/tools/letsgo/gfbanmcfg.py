"""Let's Go animation configs (.gfbanmcfg, files starting 18 00 00 00): the animation state machine (D-310, E1).

Read off the files themselves (FlatBuffers; no outside schema). The root's fields:
  0  layers: per layer, field 0 its index, field 1 its name (Base, eye01, mouth01, loop01), field 2 its mask (field 0
     the bones it may move, field 1 the materials and their values it may change)
  1  a list of joints with two angle ranges and a weight each (Head, Neck, Spine...; not read here)
  4  the state machines, one per layer: field 0 the layer's name, field 1 its top state
  5  the parameters (eye01, to_Eye_blink, Loop01_Enabled...)
  6  the clips: field 0 the label the states use, field 1 the clip's file name (anim_names reads it)
A state: field 0 its path (Top/eye01_default/eye_blink/eye01_03), 1 its type (1 entry, 2 exit, 3 any; absent a state
that plays or holds a clip, or a machine of its own), 3 its motion (field 1 -> field 0 the clip's label, field 2 its
speed, absent = 0 = held), 4 its transitions, 5 the states inside it.
A transition: field 0 the target's path, 1 whether it waits for an exit time, 2 the exit time (a share of the clip),
3 a blend time, 4 the target's start (a share of its clip), 6 its conditions (field 0 the parameter, 2 the test, 3 ->
field 0 the value)."""
import struct
from gfbmdl import T

CONFIG = b'\x18\x00\x00\x00'


def _root(d):
    return T(d, struct.unpack_from('<I', d, 0)[0])


def configs(files):
    return [d for _, d in files if d[:4] == CONFIG]


def layers(d):
    """[{name, bones: [...], values: {material: [parameter...]}}] of one config."""
    out = []
    lst = _root(d).table(0)
    if lst is None:
        return out
    for L in lst.tables(0):
        m = L.table(2)
        rec = dict(name=L.string(1), bones=[], values={})
        if m is not None:
            b = m.table(0)
            if b is not None and b.off(1):
                rec['bones'] = [x.string(0) for x in b.tables(1)]
            mp = m.table(1)
            if mp is not None and mp.off(1):
                for mt in mp.tables(1):
                    pt = mt.table(2)
                    ps = [p.string(0) for p in pt.tables(1)] if pt is not None and pt.off(1) else []
                    if ps:
                        rec['values'][mt.string(0)] = ps
        out.append(rec)
    return out


def _f(t, i):
    return round(t.scalar(i, 'f'), 6) if t.off(i) else 0.0


def _state(s):
    rec = dict(path=s.string(0), type=s.scalar(1, 'I') if s.off(1) else 0)
    mo = s.table(3) if s.off(3) else None
    if mo is not None:
        clip = mo.table(1) if mo.off(1) else None
        rec['motion'] = dict(clip=clip.string(0) if clip is not None else None, speed=_f(mo, 2))
    tr = []
    if s.off(4):
        try:
            ts = s.tables(4)
        except Exception:
            ts = []
        for t in ts:
            conds = []
            if t.off(6):
                for c in t.tables(6):
                    v = c.table(3) if c.off(3) else None
                    test = c.scalar(2, 'B')
                    # Tests 3 (a flag) and 4 (a trigger) hold one byte; the others a 32-bit integer.
                    val = 0 if v is None or not v.off(0) else (v.scalar(0, 'B') if test in (3, 4) else v.scalar(0, 'i'))
                    conds.append(dict(parameter=c.string(0), test=test, value=val))
            tr.append(dict(target=t.string(0), exit_time_on=bool(t.scalar(1, 'B')), exit_time=_f(t, 2),
                           blend=_f(t, 3), start=_f(t, 4), conditions=conds))
    rec['transitions'] = tr
    kids = []
    if s.off(5):
        try:
            kids = [_state(k) for k in s.tables(5)]
        except Exception:
            kids = []
    rec['states'] = kids
    return rec


def machines(d):
    """{layer name: its top state, as nested dicts} of one config."""
    out = {}
    lst = _root(d).table(4)
    if lst is None:
        return out
    for mm in lst.tables(0):
        top = mm.table(1)
        if top is not None:
            out[mm.string(0)] = _state(top)
    return out


def walk(state):
    """Every state under (and including) `state`, depth first."""
    yield state
    for k in state['states']:
        yield from walk(k)
