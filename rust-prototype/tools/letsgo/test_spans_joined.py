"""The joined head's review, small 7: a finely faced window of the room's own gives one short span a triangle, and stood for none of FireRed's;
what touches along a side is one thing there."""
import room_shell


def test_touching_spans_of_one_part_are_one():
    fine = [(x / 4.0, x / 4.0 + 0.25, {"window"}) for x in range(8)]
    assert room_shell.joined_spans(fine, 0.05) == [(0.0, 2.0, {"window"})]
    apart = [(0.0, 0.3, {"window"}), (1.0, 1.3, {"window"}), (0.2, 0.5, {"window"}), (0.4, 0.6, {"poster"})]
    assert room_shell.joined_spans(apart, 0.05) == [(0.4, 0.6, {"poster"}), (0.0, 0.5, {"window"}), (1.0, 1.3, {"window"})]
