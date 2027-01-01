"""BUG-5e1a7c4c, Ruby Path B4F: the band was seen as a flat grey bar with a hard edge. The made <zone>.json is what the game reads."""
import json

from test_make_zone import apart_floor_pieces, made_cave_in_both_dresses, read


def test_under_both_dresses_the_band_s_middle_and_edge_are_one_material_and_one_picture(tmp_path, monkeypatch):
    cells = ['#####', '#...#', '#.#.#', '#...#', '#####']
    floor = ['     ', ' eee ', ' cec ', ' eee ', '     ']
    first, second, said = made_cave_in_both_dresses(tmp_path, monkeypatch, floor, {'c': 'cave', 'e': 'pale'}, cells, 'cave')
    for pieces in (first, second):
        [(_, middle, _)] = apart_floor_pieces(tmp_path, pieces, '_pale_band_whole')
        [(_, edge, _)] = apart_floor_pieces(tmp_path, pieces, '_pale_band')
        assert middle['GrassTex01'] == middle['GroundTex01'] == edge['GrassTex01'] == 'band_ground', (middle, edge, said)
    model = tmp_path / 'models' / 'cavern.glb'
    if model.exists():
        assert 'pale_band' not in [m.get('name') for m in read(model.read_bytes())[0].get('materials', [])], 'a flat sheet of its own lies over the band'
