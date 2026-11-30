"""MR-8: a rule of the importer runs only on the kinds of model it was counted and looked at for. The eye rules
(EY-1 to EY-7, EY-4's resting translate) and the clearness rule (D-284, MF-13) were counted over Pokemon packs, so they
run on a Pokemon model only; a person's model is made as v0.7.3 made it (0.7.4 drew RED's and BLUE's eyes cut out by
the clearness rule). What a pack is comes from its own shaders (char2glb.is_pokemon_model), never from a list of names.
The checks over the real packs need your own Let's Go files (FIRERED_LETSGO_ROMFS) and are skipped without them.
Run: python -m pytest tools/letsgo/test_model_rules.py (or run the file)."""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image
import char2glb

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def made_up(shader, alpha, layer=None, switches=None):
    """A one-material model drawn with `shader`, its colour picture (4 x 4) all at `alpha`, one triangle over it."""
    d = tempfile.mkdtemp()
    Image.fromarray(np.dstack([np.full((4, 4, 3), 200, np.uint8), np.full((4, 4), alpha, np.uint8)]), 'RGBA').save(os.path.join(d, 'col.png'))
    textures, maps = ['col'], [('Col0Tex', 0)]
    if layer:
        Image.fromarray(np.full((4, 4, 4), 255, np.uint8), 'RGBA').save(os.path.join(d, 'lay.png'))
        textures.append('lay')
        maps.append(('LyCol0Tex', 1))
    mat = dict(name='eye', shader=shader, maps=maps, wraps={}, switches=dict(switches or {}), values={}, colors={})
    m = dict(materials=[mat], textures=textures)
    poly = dict(material=0, faces=[0, 1, 2])
    cols = {3: [(0.1, 0.1), (0.9, 0.1), (0.5, 0.9)]}
    return m, mat, d, poly, cols


def rules(m, mat, d, poly, cols):
    return char2glb.material_rules(m, mat, d, 'col', poly, cols, True)


def test_a_person_material_over_clear_texels_stays_opaque():
    for alpha in (0, 128):
        _, _, cut, blend = rules(*made_up('CharaEyeShader', alpha))
        assert (cut, blend) == (False, False), 'a person material was drawn by clearness (alpha %d)' % alpha


def test_a_pokemon_material_is_drawn_by_clearness_as_before():
    _, _, cut, blend = rules(*made_up('PokeDefaultShader', 0))
    assert (cut, blend) == (True, False), 'clear texels: a Pokemon material is cut out'
    _, _, cut, blend = rules(*made_up('PokeDefaultShader', 128))
    assert (cut, blend) == (False, True), 'partly clear texels: a Pokemon material is blended'
    _, _, cut, blend = rules(*made_up('PokeDefaultShader', 255))
    assert (cut, blend) == (False, False), 'solid texels: a Pokemon material stays solid'


def test_switches_cut_out_every_kind_of_model():
    for shader in ('CharaDefaultShader', 'PokeDefaultShader'):
        _, _, cut, _ = rules(*made_up(shader, 255, switches={'TextureAlphaTestEnable': True}))
        assert cut, '%s: the alpha-test switch no longer cuts out' % shader


def test_which_rules_run_on_which_kind_of_pack():
    person = dict(materials=[dict(shader='CharaDefaultShader'), dict(shader='CharaEyeShader')])
    pokemon = dict(materials=[dict(shader='PokeDefaultShader'), dict(shader='PokeFireCoreShader1'), dict(shader='PokeSmokeMaskShader1')])
    mixed = dict(materials=[dict(shader='PokeDefaultShader'), dict(shader='CharaEyeShader')])
    assert char2glb.rules_for(pokemon) == ('eye layer by its switches (EY-1 to EY-7)', 'eye resting translate (EY-4)',
                                           'drawn by the clearness of the texels read (D-284, MF-13)',
                                           'eye pair shows one frame, mirrored (EY-10)')
    assert char2glb.rules_for(person) == ()
    assert char2glb.rules_for(mixed) == (), 'a model with any non-Pokemon shader is not counted as a Pokemon'
    assert char2glb.rules_for(dict(materials=[])) == ()


def test_a_person_layer_is_baked_the_v073_way(monkeypatch=None):
    called = []
    real = char2glb.eye_layered, char2glb.iris_baked_073
    char2glb.eye_layered = lambda *a: called.append('eye_layered') or a[1]
    char2glb.iris_baked_073 = lambda *a: called.append('iris_baked_073') or a[1]
    try:
        rules(*made_up('CharaEyeShader', 255, layer=True))
        rules(*made_up('PokeDefaultShader', 255, layer=True, switches={'Layer1Enable': True}))
        rules(*made_up('PokeDefaultShader', 255, layer=True))
    finally:
        char2glb.eye_layered, char2glb.iris_baked_073 = real
    assert called == ['iris_baked_073', 'eye_layered'], called


def table_packs():
    """Every person's and thing's pack the people table names (people-models.json), as paths in ROMFS."""
    import json, import_letsgo_trainers
    table = json.load(open(import_letsgo_trainers.TABLE, encoding='utf8'))
    packs = sorted({r['pack'] for r in import_letsgo_trainers.wanted(table).values() if r.get('pack')})
    return [os.path.join(ROMFS, 'bin', 'archive', 'chara', 'data', 'ob' if p.startswith('ob') else 'tr', p + '.gfpak') for p in packs]


def test_every_real_pack_is_told_apart():
    if not ROMFS or not os.path.isdir(ROMFS):
        try:
            import pytest
            pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
        except ImportError:
            print('skipped: FIRERED_LETSGO_ROMFS is not set')
            return
    from test_eyes import normal_model
    import json, import_letsgo_trainers as tr
    wrong = []
    # Every person's and thing's pack the people table names (import_letsgo_trainers, BL-3109).
    packs = sorted({row['pack'] for row in tr.wanted(json.load(open(tr.TABLE, encoding='utf8'))).values() if row.get('pack')})
    assert packs, 'the people table names no pack'
    for pack in packs:
        folder = 'ob' if pack.startswith('ob') else 'tr'
        path = os.path.join(ROMFS, 'bin', 'archive', 'chara', 'data', folder, pack + '.gfpak')
        if os.path.exists(path) and char2glb.is_pokemon_model(normal_model(path)):
            wrong.append(pack + ' taken for a Pokemon')
    folder = os.path.join(ROMFS, 'bin', 'archive', 'pokemon')
    for fn in sorted(os.listdir(folder)):
        if fn.endswith('.gfpak') and not char2glb.is_pokemon_model(normal_model(os.path.join(folder, fn))):
            wrong.append(fn + ' not taken for a Pokemon')
    assert not wrong, '\n'.join(wrong)


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
