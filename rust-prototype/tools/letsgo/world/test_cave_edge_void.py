"""cave-edge-void (BUG-5e1a7c8a): MT. EMBER SUMMIT PATH 2F has open cells on the map's east edge that no way reaches; no rock was carried
past them and the black past the map stood as tall wedges at play's view."""
import pytest

import made_ground

WAY = [dict(id='d', cells=[[1, 1]], dir='south')]


def _cave(cells, **more):
    return dict(dict(zone='z', kind='cave', width=len(cells[0]), height=len(cells), cells=list(cells),
                     walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells]), **more)


def _past_east(zone, z):
    return made_ground.surface(zone, {'r': 1.0}).get((2 * len(zone['cells'][0]), 2 * z))


@pytest.mark.parametrize('mark', ['.', 'v', '~'])
def test_rock_goes_on_past_an_open_cell_no_way_reaches(mark):
    zone = _cave(['#####', '#.#' + mark + mark, '#####'], doors=WAY)
    got = _past_east(zone, 1)
    assert got and got[1] == 'lid' and got[0] >= 1.0, got


def test_the_rock_stays_away_past_a_cell_a_way_reaches_and_past_a_blank_one():
    assert _past_east(_cave(['####', '#...', '####'], doors=WAY), 1) is None
    assert _past_east(_cave(['#####', '#.#  ', '#####'], doors=WAY), 1) is None      # blank: a summit's open sky
