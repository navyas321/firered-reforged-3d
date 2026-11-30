"""FT-9: the import writes, for each Pokemon, the cylinder its model stays inside while it turns about its own vertical
axis and plays its idle on the POKeDEX page (radius from the axis, lowest and highest point, in metres as drawn). The
game sets the page's view from it once, so the model shows on its first frame. A Pokemon-only rule (MR-8): no other
model gets one. The checks over real packs need your own Let's Go files (FIRERED_LETSGO_ROMFS); skipped without them.
Run: python -m pytest tools/letsgo/test_turn_envelope.py (or run the file)."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import char2glb

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def test_the_envelope_is_the_farthest_reach_and_the_height_over_every_frame():
    a = np.array([[3.0, 0.0, 4.0], [0.0, 10.0, 0.0]])     # 5 from the axis
    b = np.array([[-1.0, -2.0, 0.0], [0.0, 4.0, -6.0]])   # 6 from the axis, 2 below
    e = char2glb.turn_envelope([a, b], 0.01, 0.05)
    assert e == dict(radius_m=0.06, low_m=0.03, high_m=0.15), e
    assert char2glb.turn_envelope([], 0.01, 0.0) is None


def test_the_clip_is_measured_in_place_as_the_model_file_plays_it():
    clip = dict(frames=2, fps=30, bones=dict(Origin=dict(trans=[(0, (5.0, 1.0, 7.0)), (1, (9.0, 2.0, -3.0))], rot=[], scale=[]),
                                             Head=dict(trans=[(0, (1.0, 1.0, 1.0))], rot=[], scale=[])))
    p = char2glb.in_place(clip)
    assert p['bones']['Origin']['trans'] == [(0, (0.0, 1.0, 0.0)), (1, (0.0, 2.0, 0.0))]
    assert p['bones']['Head'] == clip['bones']['Head'], 'only the Origin travel is taken out'
    assert clip['bones']['Origin']['trans'][0][1] == (5.0, 1.0, 7.0), 'the clip itself is not changed'
    assert char2glb.in_place(dict(frames=1, fps=30, bones={})) == dict(frames=1, fps=30, bones={})


def _skip():
    if not ROMFS or not os.path.isdir(ROMFS):
        try:
            import pytest
            pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        except ImportError:
            print('skipped: FIRERED_LETSGO_ROMFS is not set')
        return True
    return False


def test_real_packs_get_an_envelope_that_holds_their_height_and_people_get_none():
    if _skip():
        return
    import import_letsgo_pokemon as ilp
    d = tempfile.mkdtemp()
    for dex in (81, 92, 95):   # MAGNEMITE (floats), GASTLY, ONIX (long)
        pack = os.path.join(ROMFS, 'bin', 'archive', 'pokemon', 'pm%04d_00.gfpak' % dex)
        c = ilp.clips_for(pack)
        info = char2glb.convert(pack, os.path.join(d, '%d.glb' % dex), clips=None if c['Idle'] is None else c, size_rule=ilp.drawn_height)
        e = info['envelope']
        assert e and e['radius_m'] > 0 and e['high_m'] > e['low_m'], (dex, e)
        assert e['high_m'] - e['low_m'] >= max(info['check_m']) - 1e-3, (dex, e, info['check_m'])
    import json, import_letsgo_trainers as tr
    # People and things are made as the people's importer makes them (its own clips, no size rule): no envelope.
    rows = [r for r in tr.wanted(json.load(open(tr.TABLE, encoding='utf8'))).values() if r.get('pack')]
    tried = 0
    for row in rows:
        path = os.path.join(ROMFS, 'bin', 'archive', 'chara', 'data', 'ob' if row['pack'].startswith('ob') else 'tr', row['pack'] + '.gfpak')
        if not os.path.exists(path) or tried >= 3:
            continue
        info = char2glb.convert(path, os.path.join(d, row['pack'] + '.glb'), clips=tr.clips_for(path, row, by_name=True))
        assert info['envelope'] is None, row['pack'] + ' (not a Pokemon) got an envelope'
        tried += 1
    assert tried, 'no person pack found'


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
