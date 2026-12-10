"""bdsp_balls.role_spans: the nine roles cut from the capture sequences' plays and speeds, at SEQUENCE_RATE frames a second.

The speeds are chosen so each frame adds a power of two (0.9375 / 30 = 1/32, 1.875 / 30 = 1/16), so every span is exact."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_balls as bb


def play(frame, index, start):
    return (frame, 'DprModelAnimationPlayIndex', {'index': [index], 'startTime': [start]})


def speed(frame, s):
    return (frame, 'ModelSetAnimationSpeed', {'speed': [s]})


def sequences(ee101):
    return dict(ee101=ee101, ee102=[play(3, 7, 0.5)], ee103=[play(0, 8, 0.25)], ee104=[play(0, 9, 0.0)], ee105=[play(2, 10, 0.0)])


def test_the_roles_are_cut_at_the_sequences_own_plays_and_speeds():
    # ee101: the capture clip (2) from 0 at 1/32 s a frame; the speed-up at frame 16 ends the absorb (0.5 s); the resting clip (5) at frame 24
    # ends the close (8 frames at 1/16 s: 1.0 s); the capture clip again from 1.5 s is the fall.
    ee101 = [play(0, 2, 0.0), speed(0, 0.9375), speed(16, 1.875), play(24, 5, 0.0), play(40, 2, 1.5)]
    assert bb.role_spans(sequences(ee101)) == {
        'Absorb': (2, 0.0, 0.5),
        'Close': (2, 0.5, 1.0),
        'Fall': (2, 1.5, None),
        'Wait': (5, 0.0, None),
        'Open': ('entryball01', 0.0, None),
        'Rock1': (7, 0.5, None),
        'Rock2': (8, 0.25, None),
        'Rock3': (9, 0.0, None),
        'Click': (10, 0.0, None),
    }
    # No speed between the first two plays: the absorb's end is not marked, and the cut stops, named.
    with pytest.raises(bb.BallError, match='ee101 sets no speed between its first two plays'):
        bb.role_spans(sequences([play(0, 2, 0.0), play(24, 5, 0.0), play(40, 2, 1.5)]))
