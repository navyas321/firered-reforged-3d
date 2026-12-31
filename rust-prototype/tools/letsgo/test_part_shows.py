"""BUG-5e1a7c91: GOLEM rolled up had open sockets. The five plates that close them are hidden while it stands and shown by keys inside
the motion that plays; the reader counted a track that changes within a clip as shown throughout. A keyed flag is a bit a key, the
lowest bit first; a part says, for each clip where it differs from what it does standing, when it is shown."""
import struct

import char2glb
import gfbanm


class Table:
    """The one table of a keyed flag track: a vector of frames (where the kind has one) and the flags, a bit a key."""

    def __init__(self, flags, frames=None):
        self.d = bytes(flags) + struct.pack('<%dH' % len(frames or ()), *(frames or ()))
        self.vectors = [(len(frames), len(flags))] + [(len(flags), 0)] if frames else [(len(flags), 0)]

    def _vec(self, slot):
        return self.vectors[slot]


def test_a_flag_that_changes_within_a_clip_is_read_key_by_key():
    # GOLEM's own: a clip of 156 frames, frames 0, 1, 150 and 155, flags 0b101
    assert gfbanm.flag_keys(3, Table([5], (0, 1, 150, 155)), 156) == [(0, True), (1, False), (150, True), (155, False)]
    # a flag a frame: 127 is seven frames shown, the rest hidden
    assert gfbanm.flag_keys(2, Table([127, 0]), 10) == [(i, i < 7) for i in range(10)]


def test_a_part_says_when_each_clip_shows_it():
    stands = dict(visible={'plate': False}, fps=30, shows={})
    rolls = dict(visible={'plate': True}, fps=30, shows={'plate': [(0, True), (3, False), (4, False), (30, True)]})
    looks = dict(visible={'plate': False}, fps=30, shows={})       # says it hidden, as it stands: nothing of its own to say
    silent = dict(visible={}, fps=30, shows={})                    # names no such part: it stays as it stands
    clips = dict(Idle=(stands, 0.0), Attack=(rolls, 0.0), Hurt=(looks, 0.0), Faint=(silent, 0.0))
    every = {'Idle': [[0.0, False]], 'Attack': [[0.0, True], [0.1, False], [1.0, True]], 'Hurt': [[0.0, False]]}
    assert char2glb.part_shows('plate', {'plate'}, clips) == every and char2glb.part_shows('plate', set(), clips) == every
    assert char2glb.part_shows('plate', {'plate'}, dict(Idle=(stands, 0.0), Hurt=(looks, 0.0))) == {}      # as it stands, always
    extras = char2glb.part_extras('plate', {'plate'}, set(), None, None, clips)
    assert extras['lg_hidden'] is True and list(extras['lg_shows']) == ['Idle', 'Attack', 'Hurt']
    assert char2glb.part_extras('plate', {'plate'}, {'plate'}, None, None, clips) == {'lg_hidden': True}      # worn off: never drawn
