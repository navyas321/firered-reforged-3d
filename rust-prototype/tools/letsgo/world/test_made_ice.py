"""The made ice's pictures."""
import made_ice


def test_no_vein_of_the_sheet_reads_as_a_dark_streak():
    """Icefall B1F: the darker veins, laid large over four cells, stood as short black-blue strokes on the pale ice."""
    greys = list(made_ice.sheet_picture().convert('L').getdata())
    ground = sorted(greys)[len(greys) // 2]
    assert ground - min(greys) <= 24, (ground, min(greys))
    assert max(greys) - min(greys) >= 40, 'the sheet still has its light streaks and its grain'
