"""A mesh whose first picture repeats across is read with V turned, but not where that picture is clamped down and has a start, a slide down
or a sheet of cells under one another: there the file's own lay is right (design 12-28). A reading; needs FIRERED_LETSGO_ROMFS, skipped
without it. Run: python -m pytest tools/letsgo/test_move_mesh_v.py"""
import math
import os
import struct

import pytest

import lg_particle
from moves import lg_particles, made

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')
PARTICLE = os.path.join(ROMFS, 'bin', 'battle', 'waza', 'particle')
needs_files = pytest.mark.skipif(not (ROMFS and os.path.isdir(PARTICLE)), reason="needs the player's Let's Go files")


def mesh(move, name, emitter):
    with open(os.path.join(PARTICLE, move, name + '.ptcl'), 'rb') as f:
        return next(e['mesh'] for e in lg_particles.read(f.read()) if e['name'] == emitter and 'mesh' in e)


def rows_by_radius(m):
    """(V at the innermost points, V at the outermost) of a flat ring."""
    far = [math.hypot(p[0], p[1]) for p in m['pos']]
    return tuple(sum(uv[1] for r, uv in zip(far, m['uv']) if abs(r - edge) < 0.5) / sum(abs(r - edge) < 0.5 for r in far)
                 for edge in (min(far), max(far)))


def as_filed(move, name, emitter):
    """The same mesh's picture places as the file holds them."""
    with open(os.path.join(PARTICLE, move, name + '.ptcl'), 'rb') as f:
        data = f.read()
    flat = lg_particle.flatten(lg_particle.walk(data, 0x40))
    for es in (s for s in flat if s['tag'] == 'ESET'):
        for e in (k for k in flat if k['tag'] == 'EMTR' and es['at'] < k['at'] < es['at'] + es['size']):
            if lg_particle.cstr(data, e['data'] + 0x10) == emitter:
                number = struct.unpack_from('<Q', data, e['data'] + lg_particles.PRIMITIVE)[0]
                return lg_particles._meshes(data, flat)[number]['uv']


@needs_files
def test_a_repeating_picture_s_mesh_is_turned():
    of = ('ew034', 'ew034_jump', 'nor_circle01')
    assert mesh(*of)['uv'] == [[u, pytest.approx(1.0 - v, abs=1e-3)] for u, v in as_filed(*of)]


@needs_files
def test_a_clamped_picture_s_mesh_is_as_filed():
    of = ('ew030', 'ew030_df_hit', 'roll')
    assert mesh(*of)['uv'] == as_filed(*of)


def middle_v(m):
    """(V of the points on the axis, V of the outermost ones) of a dish."""
    far = [math.hypot(p[0], p[1]) for p in m['pos']]
    edge = max(far)
    return (sum(uv[1] for r, uv in zip(far, m['uv']) if r < 0.5) / sum(r < 0.5 for r in far),
            sum(uv[1] for r, uv in zip(far, m['uv']) if abs(r - edge) < 0.5) / sum(abs(r - edge) < 0.5 for r in far))


@needs_files
def test_a_clamped_picture_with_a_start_or_a_sheet_is_as_filed():
    """A picture clamped down whose file gives it a start or a slide down, or whose sheet has cells under one another, is laid as the file
    lays the mesh (design 12-28, rings and bursts: TRI ATTACK's rings, JUMP KICK's crown)."""
    inner, outer = rows_by_radius(mesh('ew161', 'ew161_fire_tail', 'ring'))
    assert inner > 0.9 and outer < 0.1, (inner, outer)
    for name in ('hit_ring_back2', 'hit_ring'):
        at_axis, at_rim = middle_v(mesh('ew026', 'ew026_foot', name))
        assert at_axis > 0.99 and at_rim < 0.01, (name, at_axis, at_rim)


def lit_to(move, name, emitter, age, step=0.570):
    """The largest radius of the ring the picture lights `age` frames on: the maker's own record (`made.merge`), the player's sum (V times
    the down times, plus the slide by age, plus where it starts), the clamped picture whole from `step` down (measured in its file)."""
    with open(os.path.join(PARTICLE, move, name + '.ptcl'), 'rb') as f:
        record = next(e for e in lg_particles.read(f.read(), places=True) if e['name'] == emitter and 'mesh' in e)
    slot = {'slot': 0, 'picture': 'p', 'file': 'p', 'across': 1, 'down': 1, 'frames': 1, 'wrap': ['repeat', 'clamp'], 'repeat': [1, 1]}
    e, = made.merge({'steps': []}, {'f': [record]}, {'f': {'emitters': [{'name': emitter, 'slots': [slot]}]}})['files']['f']
    m = e['mesh']
    times, slid = e['slide'][0][1], e['slide'][0][3]
    start = e.get('slide_at', [[0, 0]])[0][1]
    lit = [math.hypot(p[0], p[1]) for p, uv in zip(m['pos'], m['uv']) if min(max(uv[1] * times + slid * age + start, 0.0), 1.0) >= step]
    rows = sorted({(round(math.hypot(p[0], p[1]), 2), uv[1]) for p, uv in zip(m['pos'], m['uv'])})
    # between two rows the step falls where V meets it
    found = max(lit, default=0.0)
    for (r0, v0), (r1, v1) in zip(rows, rows[1:]):
        a, b = (min(max(v * times + slid * age + start, 0.0), 1.0) for v in (v0, v1))
        if a >= step > b:
            found = max(found, r0 + (r1 - r0) * (a - step) / (a - b))
    return found


@needs_files
def test_tri_attack_s_ring_is_a_thin_line_over_its_life():
    of = ('ew161', 'ew161_fire_tail', 'ring')
    assert 21.5 < lit_to(*of, 0) < 22.5, lit_to(*of, 0)
    assert lit_to(*of, 8) < 19.5, lit_to(*of, 8)
    assert lit_to(*of, 12) == 0.0, lit_to(*of, 12)
