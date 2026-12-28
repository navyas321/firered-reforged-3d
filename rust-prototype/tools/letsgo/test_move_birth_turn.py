"""The judge's HARDEN (BUG-8510b885, 12-28), two rules of the reader for every move's cards: a card's turn at birth about the line
of sight was read only as a half turn, so kirakira's eighth turn was lost and its stars stood as a + where Let's Go's stand as an X;
and our own rule drew standing sparkles over the body, where a star behind the body is hidden by it in the real game."""
import math

from moves import lg_particles
from test_move_particles import block, vfxb

EIGHTH = math.pi / 4


def read(**block_args):
    return lg_particles.read(vfxb(block(**block_args), block()))[0]


def test_a_card_born_an_eighth_turned_keeps_it():
    assert read(floats=[(0x708, EIGHTH)])['rotation'] == round(EIGHTH, 4)


def test_a_card_born_a_quarter_turned_the_other_way_keeps_its_sign():
    assert read(floats=[(0x708, -2 * EIGHTH)])['rotation'] == round(-2 * EIGHTH, 4)


def test_a_half_turn_reads_as_it_did():
    assert read(floats=[(0x708, -math.pi)])['rotation'] == round(math.pi, 4)


def test_a_filled_balls_standing_sparkles_keep_the_files_depth_test():
    e = read(floats=[(0x85c, 20.0), (0x860, 20.0), (0x864, 20.0)], bytes_=[(0x838, 7), (0x89e, 1), (0x899, 1)])
    assert e['shape'] == 'ball' and e['blend'] == 'add' and 'through' not in e
