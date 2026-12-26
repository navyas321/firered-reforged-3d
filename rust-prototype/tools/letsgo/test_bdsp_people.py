"""bd-trainer-classes: Brilliant Diamond's people for the trainer classes Let's Go lacks (bdsp_people.py). No game file: skeletons, clips and tables are made up."""
import json
import math
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_clips as bc  # noqa: E402
import bdsp_people as bp  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
IDENT = (0.0, 0.0, 0.0, 1.0)


def prefab(spec):
    """A prefab's transforms from [(name, parent name or None, translation, rotation)]: {id: dict(name, parent, t, q, s, children, go)}."""
    first = {}
    for i, (name, _, _, _) in enumerate(spec):
        first.setdefault(name, i + 1)
    trs = {}
    for i, (name, parent, t, q) in enumerate(spec):
        trs[i + 1] = dict(name=name, parent=first[parent] if parent else None, t=t, q=q, s=(1.0, 1.0, 1.0), children=[], go=(i + 1) * 10)
    for i, (name, parent, _, _) in enumerate(spec):
        if parent:
            trs[first[parent]]['children'].append(i + 1)
    return trs


# The field body: a short chain. The battle body: the same bones one level deeper (Spine1 has a Chest between it and Spine2) and a leg twice as long.
FIELD = prefab([('fc', None, (0, 0, 0), IDENT), ('Origin', 'fc', (0, 0, 0), IDENT), ('Waist', 'Origin', (0, 0.5, 0), IDENT), ('Hips', 'Waist', (0, 0, 0), IDENT),
                ('LThigh', 'Hips', (0.1, 0, 0), IDENT), ('LLeg', 'LThigh', (0, -0.2, 0), IDENT), ('LFoot', 'LLeg', (0, -0.2, 0), IDENT),
                ('Spine1', 'Waist', (0, 0.1, 0), IDENT), ('Spine2', 'Spine1', (0, 0.1, 0), IDENT), ('Skirt', 'Hips', (0, 0, 0), IDENT)])
BATTLE = prefab([('tr', None, (0, 0, 0), IDENT), ('Origin', 'tr', (0, 0, 0), IDENT), ('Waist', 'Origin', (0, 1.0, 0), IDENT), ('Hips', 'Waist', (0, 0, 0), IDENT),
                 ('LThigh', 'Hips', (0.1, 0, 0), IDENT), ('LLeg', 'LThigh', (0, -0.4, 0), IDENT), ('LFoot', 'LLeg', (0, -0.4, 0), IDENT),
                 ('Spine1', 'Waist', (0, 0.2, 0), IDENT), ('Chest', 'Spine1', (0, 0.05, 0), IDENT), ('Spine2', 'Chest', (0, 0.15, 0), IDENT),
                 ('Skirt', 'Hips', (0, 0, 0), IDENT), ('Skirt', 'Waist', (0, 0, 0), IDENT)])      # Skirt twice: a name held twice is not matched


def h(trs, name):
    pid = next(p for p, t in trs.items() if t['name'] == name)
    from bdsp_reader import tpath
    return bc.crc_path(tpath(trs, pid))


def test_the_class_table_is_ten_distinct_people_of_the_battle_model_names():
    assert len(bp.CLASSES) == 10
    assert len({c[0] for c in bp.CLASSES}) == len({c[1] for c in bp.CLASSES}) == len({c[2] for c in bp.CLASSES}) == 10
    for pic, key, model, label in bp.CLASSES:
        assert pic.startswith('TRAINER_PIC_') and key.startswith(bp.BD_PREFIX) and model.startswith('tr') and label.endswith('_01')
        assert bp.field_model(model) == 'fc' + model[2:]


def test_the_class_to_model_table_is_the_games_own_and_a_row_that_says_another_model_stops_the_stage():
    rows = [dict(LabelTrType='DP_Trainers_Type_TR_' + label, ModelID=model) for _, _, model, label in bp.CLASSES]
    bp.check_table(rows)
    good = list(rows)
    rows[1] = dict(rows[1], ModelID='tr9999_00')
    try:
        bp.check_table(rows)
    except bp.PeopleError as e:
        assert 'BATTLEG_01' in str(e) and 'TRAINER_PIC_CRUSH_GIRL' in str(e)
    else:
        raise AssertionError('a class the table gives another model must stop the stage')
    try:
        bp.check_table(good[:3])
    except bp.PeopleError as e:
        assert 'has no class' in str(e)
    else:
        raise AssertionError('a class the table lacks must stop the stage')


def test_the_people_table_names_each_classes_person_by_the_same_key():
    """people-models.json: the eleven class pictures each carry the `bd` key CLASSES gives, over the Let's Go stand-in pack they had; no other row has one."""
    table = json.load(open(os.path.join(HERE, '..', '..', 'people-models.json'), encoding='utf-8'))
    got = {pic: row['bd'] for pic, row in table['pics'].items() if 'bd' in row}
    assert got == {pic: key for pic, key, _, _ in bp.CLASSES}
    for pic in got:
        assert table['pics'][pic].get('pack'), '%s keeps its Let\'s Go stand-in pack (what a player without the game files sees)' % pic
    assert not [k for k, row in table['kinds'].items() if 'bd' in row]


def test_a_bone_is_matched_by_its_name_whatever_its_path_and_a_doubled_name_is_not_matched():
    m = bp.bone_map(FIELD, BATTLE)
    assert m[h(FIELD, 'Spine2')] == h(BATTLE, 'Spine2'), 'the battle body hangs Spine2 under a Chest: the paths differ, the names match'
    assert h(FIELD, 'Spine2') != h(BATTLE, 'Spine2')
    for n in ('Origin', 'Waist', 'Hips', 'LThigh', 'LLeg', 'LFoot', 'Spine1'):
        assert m[h(FIELD, n)] == h(BATTLE, n), n
    assert h(FIELD, 'Skirt') not in m, 'Skirt is twice in the battle body: it is not guessed'
    assert len(m) == 8, 'the eight names both bodies hold once'


def test_the_hips_travel_is_scaled_by_the_ratio_of_the_two_legs():
    assert math.isclose(bp.leg_length(FIELD), 0.4) and math.isclose(bp.leg_length(BATTLE), 0.8)
    assert math.isclose(bp.leg_ratio(FIELD, BATTLE), 2.0)
    try:
        bp.leg_ratio(prefab([('fc', None, (0, 0, 0), IDENT), ('Origin', 'fc', (0, 0, 0), IDENT)]), BATTLE)
    except bp.PeopleError:
        pass
    else:
        raise AssertionError('a skeleton with no leg has no ratio')


class OneKey:
    """A made-up clip: a rotation and a translation of Hips and LThigh, one frame."""
    name, start, stop, rate, loop = 'walk_f', 0.0, 0.5, 30.0, True

    def __init__(self, keys):
        self.keys = keys

    def times(self):
        return [0.0, 0.5]

    def sample(self, t):
        return {h_: dict(ch) for h_, ch in self.keys.items()}


def test_a_field_key_is_turned_by_the_difference_of_the_rests_and_its_travel_is_scaled():
    battle = {pid: dict(t) for pid, t in BATTLE.items()}
    quarter = (math.sin(math.radians(10)), 0.0, 0.0, math.cos(math.radians(10)))          # the battle body's LThigh rests 20 degrees about x
    for pid, t in battle.items():
        if t['name'] == 'LThigh':
            t['q'] = quarter
    field_hips, field_thigh = h(FIELD, 'Hips'), h(FIELD, 'LThigh')
    clip = OneKey({field_hips: dict(pos=(0.0, 0.1, 0.3)), field_thigh: dict(rot=IDENT)})
    r = bp.Retargeted(clip, bp.bone_map(FIELD, battle), *bp.rests(FIELD, battle, None), bp.leg_ratio(FIELD, battle))
    out = r.sample(0.0)
    hips = out[h(battle, 'Hips')]['pos']
    assert hips == (0.0, 0.2, 0.6), 'the hips moved 0.1 and 0.3 from their rest (0, 0, 0): twice that on a leg twice as long'
    thigh = out[h(battle, 'LThigh')]['rot']
    assert all(abs(a - b) < 1e-9 for a, b in zip(thigh, quarter)), 'a field thigh at its rest is the battle thigh at ITS rest, not the field one'
    assert h(FIELD, 'Skirt') not in out and len(out) == 2


def test_too_few_shared_bones_is_no_walk_and_says_so():
    try:
        bp.retarget(OneKey({}), FIELD, BATTLE)
    except bp.PeopleError as e:
        assert 'share' in str(e)
    else:
        raise AssertionError('eight shared bones are not a body')


def test_the_entry_is_in_the_shape_of_the_game_s_with_the_bodys_own_height():
    e = bp.entry_of('bd_trainer_lady', 'tr0047_00', {'Idle': dict(seconds=1.33), 'Walk': dict(seconds=0.5), 'Throw': dict(seconds=2.3)},
                    {'Idle': 0.0, 'Walk': 0.5}, 1.6952, 'abc', dict(stride_speed=[0, 4.0, 0]))
    assert e['key'] == e['bd_key'] == 'bd_trainer_lady' and e['file'] == 'models/bd_trainer_lady/bd_trainer_lady.glb'
    assert e['height'] == 1.6952 and e['moves'] == 'walk' and e['clip_speed'] == [0.0, 0.5, 0.0] and e['stride_speed'] == [0, 4.0, 0]
    assert e['clips'] == ['Idle', 'Throw', 'Walk'] and 'scale' not in e
    try:
        bp.entry_of('k', 'm', {}, {}, 0, 'abc')
    except bp.PeopleError:
        pass
    else:
        raise AssertionError('a body of no height is no size')


def test_the_stage_asks_only_for_the_person_files_the_game_holds():
    class Game:
        files = {'Data/StreamingAssets/AssetAssistant/Characters/persons/battle/tr1010_00', 'Data/StreamingAssets/AssetAssistant/Characters/persons/field/fc1010_00',
                 'Data/StreamingAssets/AssetAssistant/Characters/persons/battle/tr1007_00'}
    got = bp.needed_paths(Game)
    assert len(got) == 3 and all(p in Game.files for p in got)
    assert bp.needed_paths(type('Empty', (), {'files': set()})) == []


def test_a_player_without_the_files_has_no_person_and_the_manifest_is_as_it_was():
    """The fallback: no person file in the RomFS, so every class is listed as not made, nothing is written but an unchanged manifest, and the game draws the stand-in."""
    with tempfile.TemporaryDirectory() as romfs, tempfile.TemporaryDirectory() as out:
        models = os.path.join(out, 'models')
        os.makedirs(models)
        before = [dict(key='bulbasaur', file='models/bulbasaur/bulbasaur.glb')]
        with open(os.path.join(models, 'slice-models.json'), 'w', encoding='utf-8') as f:
            json.dump(before, f)
        failed = bp.make_people(romfs, out, object(), log=lambda s: None)
        assert sorted(failed) == sorted(c[1] for c in bp.CLASSES)
        assert all('holds no' in why for why in failed.values())
        assert json.load(open(os.path.join(models, 'slice-models.json'), encoding='utf-8')) == before
        assert os.listdir(models) == ['slice-models.json']


def test_the_picture_is_tinted_by_the_masks_three_channels():
    from PIL import Image
    col = Image.new('RGBA', (4, 1), (200, 200, 200, 255))
    mask = Image.new('RGBA', (4, 1))
    mask.putdata([(255, 0, 0, 255), (0, 255, 0, 255), (0, 0, 255, 255), (0, 0, 0, 255)])
    out = bp.bake(col, mask, (1.0, 0.5, 0.0), (0.0, 1.0, 0.5), (0.5, 0.0, 1.0)).getdata()
    assert out[0] == (200, 100, 0, 255), 'red is the skin colour'
    assert out[1] == (0, 200, 100, 255), 'green is the primary colour'
    assert out[2] == (100, 0, 200, 255), 'blue is the secondary colour'
    assert out[3] == (200, 200, 200, 255), 'a pixel in none is the picture as it is'
    small = Image.new('RGBA', (1, 1), (255, 0, 0, 255))          # a mask smaller than the picture (a body's is 8 by 8) is stretched over it
    assert set(bp.bake(Image.new('RGBA', (8, 8), (100, 100, 100, 255)), small, (0.5, 0.5, 0.5), (1, 1, 1), (1, 1, 1)).getdata()) == {(50, 50, 50, 255)}


def _made_up_person():
    """What read_person hands over for a tiny made-up body (the reader's own made-up prefab, mesh, picture and walk clip): no game file, no Unity package."""
    import bdsp_reader as br
    import test_bdsp_reader as tr
    sk = br.Skeleton(tr.prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
    clip = bc.Clip(tr.walk_clip())
    ibm = [[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]
    mesh = dict(name='Body', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1.6, 0))], nrm=[br.convert_vertex((0, 0, 1))] * 3, uv=[(0, 1), (1, 1), (0, 0)],
                joints=[(0, 0, 0, 0)] * 3, weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[ibm], prims=[(br.convert_triangles([(0, 1, 2)]), 0)], hidden=False)
    mat = tr.material('Body', tr.tiny_png(), (br.GL_MIRROR, br.GL_REPEAT))
    chosen = {'BattleIdle': ('wait_b', clip), 'Idle': ('wait_f', clip), 'Walk': ('walk_f', clip)}
    return sk, [mesh], [mat], chosen, dict(model='tr1007_00', materials=[], undrawn_submeshes=[])


def test_make_person_runs_to_the_end_on_a_made_up_body_and_writes_its_glb_and_entry():
    """The stage's step for one class, from the body the reader hands over to the folder, the .glb and the entry (the read itself needs the game's bundles)."""
    saved = bp.read_person
    bp.read_person = lambda romfs, model, bu: _made_up_person()
    try:
        with tempfile.TemporaryDirectory() as models:
            cls = bp.CLASSES[0]
            e = bp.make_person('romfs', models, cls, object(), lambda path: 1.66, lambda data, key, recorded, path: dict(stride_speed=[0.0, 3.5, 0.0]))
            assert e['key'] == cls[1] == e['bd_key'] and e['bd_model'] == cls[2] and e['source'] == 'bdsp'
            assert e['height'] == 1.66 and e['stride_speed'] == [0.0, 3.5, 0.0]
            glb = os.path.join(models, cls[1], cls[1] + '.glb')
            assert os.path.getsize(glb) > 0 and e['file'] == 'models/%s/%s.glb' % (cls[1], cls[1])
            with open(glb, 'rb') as f:
                assert f.read(4) == b'glTF', 'a real glb was written'
            assert not os.path.exists(glb + '.new')
    finally:
        bp.read_person = saved


def test_make_people_lists_a_person_that_fails_and_keeps_the_others():
    saved_read = bp.read_person
    calls = []

    def read(romfs, model, bu):
        calls.append(model)
        if model == bp.CLASSES[1][2]:
            raise bp.PeopleError('%s: the game holds no file' % model)
        return _made_up_person()
    bp.read_person = read
    try:
        import bdsp_measure
        import bdsp_stages
        sm, sf = bdsp_measure.own_height, bdsp_stages.measured_fields
        bdsp_measure.own_height = lambda path: 1.5
        bdsp_stages.measured_fields = lambda data, key, recorded, path: {}
        try:
            with tempfile.TemporaryDirectory() as out:
                failed = bp.make_people('romfs', out, object(), log=lambda s: None)
                assert list(failed) == [bp.CLASSES[1][1]] and 'holds no file' in failed[bp.CLASSES[1][1]]
                made = json.load(open(os.path.join(out, 'models', 'slice-models.json'), encoding='utf-8'))
                assert len(made) == len(bp.CLASSES) - 1 and len(calls) == len(bp.CLASSES)
        finally:
            bdsp_measure.own_height, bdsp_stages.measured_fields = sm, sf
    finally:
        bp.read_person = saved_read


def test_a_lady_is_the_young_woman_she_is_on_the_field():
    """FireRed's class LADY is a rich girl. She is no Brilliant Diamond class (its MADAM is an old lady): her battle draws the person
    she is on the field (LADY SELPHY wears WOMAN_2), and a battle with no person there the same model."""
    import json
    assert 'TRAINER_PIC_LADY' not in {c[0] for c in bp.CLASSES}
    with open(os.path.join(os.path.dirname(__file__), '..', '..', 'people-models.json'), encoding='utf-8') as f:
        table = json.load(f)
    row = table['pics']['TRAINER_PIC_LADY']
    assert 'bd' not in row and row['pack'] == table['kinds']['WOMAN_2']['pack']
