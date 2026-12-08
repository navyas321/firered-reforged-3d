"""0.20.0 stages of the Brilliant Diamond importer (bdsp_stages.py, and bdsp_import.finish) on made-up table rows and a made-up prefab.
No game file and no Unity package. Run: python -m pytest tools/letsgo/test_bdsp_stages.py"""
import json
import os
import sys
import types

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_clips as bc
import bdsp_import as bi
import bdsp_reader as br
import bdsp_stages as st
import bdsp_unity as bu
import test_bdsp_reader as tr


def timing(kind, sex=0, form=0, **hits):
    """A MotionTimingData row with every attack column of the table (-1 = no hit), the given ones set."""
    return dict({c: -1 for c in st.TIMING_MOTIONS}, MonsNo=kind, FormNo=form, Sex=sex, **hits)


def info(r, **kw):
    return dict(r, BattleScale=1, WalkSpeed=1, RunSpeed=2, **kw)


def row(kind, form=0, sex=0, rare=0, bundle=None):
    return dict(MonsNo=kind, FormNo=form, Sex=sex, Rare=rare, AssetBundleName=bundle or 'pm%04d_%02d_%02d' % (kind, form, rare))


def test_a_kind_gets_its_normal_shiny_and_female_looks_from_the_table():
    cat = [row(152, 0, 0, 0), row(152, 0, 0, 1), row(152, 0, 1, 0, 'pm0152_01_00'), row(152, 0, 1, 1, 'pm0152_01_01'),
           row(153, 0, 0, 0), row(153, 0, 0, 1),
           row(201, 0, 2, 0), row(201, 5, 2, 0), row(201, 5, 2, 1), row(201, 40, 2, 0),
           row(386, 3, 2, 0), row(386, 4, 2, 0), row(494, 0, 0, 0)]
    v = {x['key']: x for x in st.choose_variants(cat)}
    assert sorted(v) == ['bd0152', 'bd0153', 'bd0201', 'bd0201_f05', 'bd0386_f03'], sorted(v)
    assert 'bd0386' not in v and 'bd0201_f40' not in v and 'bd0386_f04' not in v, 'form 40 of Unown and form 4 of Deoxys are not the game\'s; kind 494 is no kind'
    assert [f for _, _, f in st.files_of(v['bd0152'])] == ['bd0152.glb', 'bd0152_shiny.glb', 'bd0152_female.glb', 'bd0152_female_shiny.glb']
    assert [f for _, _, f in st.files_of(v['bd0153'])] == ['bd0153.glb', 'bd0153_shiny.glb'], 'no female row, no female look'
    assert [f for _, _, f in st.files_of(v['bd0201_f05'])] == ['bd0201_f05.glb', 'bd0201_f05_shiny.glb']
    assert st.kind_key(201, 5) == 'bd0201_f05' and st.kind_key(152) == 'bd0152'


def test_a_female_row_that_names_the_males_bundle_is_no_second_look():
    cat = [row(160, 0, 0, 0, 'pm0160_00_00'), row(160, 0, 1, 0, 'pm0160_00_00')]
    (v,) = st.choose_variants(cat)
    assert v['female'] is None


def test_a_look_equal_to_the_one_it_varies_is_dropped():
    kept = st.keep_looks({'normal': b'a', 'shiny': b'a', 'female': b'b', 'female_shiny': b'b'})
    assert list(kept) == ['normal', 'female'], 'the shiny equals the normal; the female shiny equals the female'
    kept = st.keep_looks({'normal': b'a', 'shiny': b's', 'female': b'f', 'female_shiny': b's'})
    assert list(kept) == ['normal', 'shiny', 'female', 'female_shiny']
    with pytest.raises(ValueError):
        st.keep_looks({'shiny': b'a'})


def test_the_games_numbers_are_read_by_name_and_a_missing_name_says_which_fields_there_are():
    cat = [dict(row(152), BattleScale=1.5, WalkSpeed=1.0, RunSpeed=3.0), dict(row(152, 0, 0, 1), BattleScale=9, WalkSpeed=9, RunSpeed=9)]
    assert st.kind_numbers(cat) == {(152, 0): dict(scale=1.5, walk=1.0, run=3.0)}
    with pytest.raises(st.TableError) as e:
        st.kind_numbers([dict(row(152), Weight=3)])
    assert 'Weight' in str(e.value) and 'WalkSpeed' not in str(e.value).split('fields:')[1]


def test_hit_frames_are_the_nonnegative_numbers_of_the_attack_columns():
    rows = [dict(timing(152, Buturi01=12, Kick=20, BodyBlow=5), Cry=3, Name='x'), timing(153)]
    assert st.hit_frames(rows) == {(152, 0, 0): {'buturi01': 12, 'kick': 20, 'bodyblow': 5}}
    with pytest.raises(st.TableError):
        st.hit_frames([dict(Kind=1)])


def test_a_missing_attack_column_is_an_error_not_a_motion_without_a_hit():
    r = timing(152, Kick=20)
    del r['Peck']
    with pytest.raises(st.TableError) as e:
        st.hit_frames([r])
    assert 'Peck' in str(e.value)


def test_a_clip_speed_the_importer_could_not_measure_is_an_error():
    v = st.choose_variants([row(152)])[0]
    with pytest.raises(KeyError):
        st.manifest_entry(v, {'normal': ('x', 'a')}, {'Idle': {}}, speed={'Idle': 0.0, 'Walk': 1.0})


def test_what_the_table_lacks_of_what_was_asked_is_named():
    cat = [row(152), row(201), row(351)] + [row(201, f) for f in range(1, 28)]
    vs = st.choose_variants(cat)
    problems = st.coverage_problems([152, 153, 201, 351], {152, 201, 351}, vs)
    assert problems == ['kind 153 is not in the game table', 'kind 351 has 1 of its 4 forms in the table']
    assert st.coverage_problems([152], {152}, st.choose_variants([row(152, 0, 0, 1)])) == ['kind 152 has no Rare 0 row, so no model can be made']
    assert st.coverage_problems([152, 201], {152, 201}, vs) == []


def test_a_look_the_table_holds_no_shiny_row_for_is_named():
    v = st.choose_variants([row(152), row(152, 0, 1, 0, 'pm0152_01_00')])[0]
    assert st.shiny_problems(v) == ['no Rare 1 row for the normal look', 'no Rare 1 row for the female look']
    v = st.choose_variants([row(152), row(152, 0, 0, 1)])[0]
    assert st.shiny_problems(v) == []


def test_hit_frames_are_kept_per_sex_and_the_female_look_takes_the_female_row():
    rows = [timing(152, 0, Kick=20), timing(152, 1, Kick=31)]
    hits = st.hit_frames(rows)
    assert hits[(152, 0, 0)] == {'kick': 20} and hits[(152, 0, 1)] == {'kick': 31}
    v = st.choose_variants([row(152, 0, 0, 0), row(152, 0, 1, 0, 'pm0152_01_00')])[0]
    e = st.manifest_entry(v, {'normal': ('x', 'a'), 'female': ('y', 'b')}, {'Idle': {}}, hits=hits[(152, 0, 0)], female_hits=hits[(152, 0, 1)], speed=dict(Idle=0.0, Walk=1.0, Run=2.0))
    assert e['hit_frames'] == {'kick': 20} and e['female_hit_frames'] == {'kick': 31}


def made_up_bu(png_of):
    """A stand-in for bdsp_unity: every row reads as the tests' made-up prefab, its colour picture chosen by the row's Rare."""
    def read_kind(romfs, r):
        sk = br.Skeleton(tr.prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
        ibm = [[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]
        mesh = dict(name='Body', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1, 0))], nrm=[br.convert_vertex((0, 0, 1))] * 3,
                    uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3, weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[ibm],
                    prims=[(br.convert_triangles([(0, 1, 2)]), 0)], hidden=False)
        mat = dict(name='Body', png=png_of(r), wrap=(br.GL_MIRROR, br.GL_REPEAT), double=False, alpha='OPAQUE')
        clip = bc.Clip(tr.walk_clip())
        chosen = {role: ('fi20_walk01', clip) for role in ('Idle', 'Walk', 'Run', 'Attack', 'Hurt')}
        return sk, [mesh], [mat], chosen, dict(missing_roles=['Faint'], materials=[], skipped_renderers=[])
    return types.SimpleNamespace(read_kind=read_kind, read_motion_timing=lambda romfs: [timing(k, sex, Buturi01=7 + sex) for k in (152, 153) for sex in (0, 1)])


def test_the_finished_importer_writes_models_and_a_manifest_beside_letsgos(tmp_path):
    other = tr.tiny_png()[:-12] + b'\x00' * 12    # a different byte string; the glb only carries it
    cat = [dict(row(152), BattleScale=1.5, WalkSpeed=1.0, RunSpeed=3.0), dict(row(152, 0, 0, 1), BattleScale=1.5, WalkSpeed=1.0, RunSpeed=3.0),
           dict(row(153), BattleScale=1.0, WalkSpeed=1.0, RunSpeed=2.0), dict(row(153, 0, 0, 1), BattleScale=1.0, WalkSpeed=1.0, RunSpeed=2.0)]
    bu = made_up_bu(lambda r: other if (r['MonsNo'] == 152 and r['Rare']) else tr.tiny_png())
    models = tmp_path / 'models'
    models.mkdir()
    (models / 'slice-models.json').write_text(json.dumps([dict(key='pikachu', file='models/pikachu/pikachu.glb')]))
    assert bi.finish('romfs', str(tmp_path), [152, 153], cat, bu) == 0
    assert sorted(os.listdir(models / 'bd0152')) == ['bd0152.glb', 'bd0152_shiny.glb']
    assert os.listdir(models / 'bd0153') == ['bd0153.glb'], 'a shiny that is the normal is not kept'
    manifest = json.loads((models / 'slice-models.json').read_text())
    assert [e['key'] for e in manifest] == ['pikachu', 'bd0152', 'bd0153'], 'Let\'s Go\'s entries are left as they were'
    e = manifest[1]
    assert e['source'] == 'bdsp' and e['dex'] == 152 and e['shiny_file'] == 'models/bd0152/bd0152_shiny.glb' and 'shiny_sha256' in e
    assert e['bd_scale'] == 1.5 and e['bd_run'] == 3.0 and e['missing_roles'] == ['Faint']
    assert e['clip_speed'][1] == pytest.approx(2.0, abs=1e-3), 'the walk clip travels 2 m in a second'
    assert 'shiny_file' not in manifest[2]
    report = json.loads((tmp_path / 'bdsp-report.json').read_text())
    assert report['written'] == 2 and report['failed'] == {}


def test_a_bad_kind_is_listed_and_the_rest_go_on(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    good = bu.read_kind
    def read_kind(romfs, r):
        if r['MonsNo'] == 153:
            raise ValueError('no battle prefab')
        return good(romfs, r)
    bu.read_kind = read_kind
    cat = [info(row(152)), info(row(152, 0, 0, 1)), info(row(153)), info(row(153, 0, 0, 1))]
    assert bi.finish('romfs', str(tmp_path), [152, 153], cat, bu) == 1
    report = json.loads((tmp_path / 'bdsp-report.json').read_text())
    assert report['written'] == 1 and list(report['failed']) == ['bd0153']


def test_a_table_with_other_names_ends_the_run_naming_the_fields(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    with pytest.raises(st.TableError) as e:
        bi.finish('romfs', str(tmp_path), [152], [row(152)], bu)
    assert 'fields' in str(e.value)


def test_a_female_look_that_cannot_be_read_fails_that_kind_and_the_run(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    good = bu.read_kind

    def read_kind(romfs, r):
        if int(r['Sex']) == 1:
            raise AttributeError("'NoneType' object has no attribute 'read'")
        return good(romfs, r)
    bu.read_kind = read_kind
    cat = [info(row(152)), info(row(152, 0, 0, 1)), info(row(152, 0, 1, 0, 'pm0152_01_00')), info(row(152, 0, 1, 1, 'pm0152_01_01'))]
    assert bi.finish('romfs', str(tmp_path), [152], cat, bu) == 1
    report = json.loads((tmp_path / 'bdsp-report.json').read_text())
    assert list(report['failed']) == ['bd0152'] and 'female' in report['failed']['bd0152'] and report['written'] == 0


def female_cat():
    return [info(row(152)), info(row(152, 0, 0, 1)), info(row(152, 0, 1, 0, 'pm0152_01_00')), info(row(152, 0, 1, 1, 'pm0152_01_01'))]


def test_a_female_look_takes_the_female_hit_row_even_when_its_model_is_the_males(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())       # every look is the same picture: the female model is dropped as identical to the male
    assert bi.finish('romfs', str(tmp_path), [152], female_cat(), bu) == 0
    e = json.loads((tmp_path / 'models' / 'slice-models.json').read_text())[0]
    assert 'female_file' not in e and e['hit_frames'] == {'buturi01': 7} and e['female_hit_frames'] == {'buturi01': 8}


def test_a_female_look_with_no_hit_row_of_its_own_fails_the_run(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    bu.read_motion_timing = lambda romfs: [timing(152, 0, Buturi01=7), timing(153, 0, Buturi01=7)]
    assert bi.finish('romfs', str(tmp_path), [152], female_cat(), bu) == 1
    report = json.loads((tmp_path / 'bdsp-report.json').read_text())
    assert 'female look' in report['failed']['bd0152']


def test_a_kind_asked_that_the_table_does_not_hold_fails_the_run_and_a_kind_with_no_shiny_row_fails_that_kind(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    cat = [info(row(152)), info(row(152, 0, 0, 1)), info(row(153))]
    assert bi.finish('romfs', str(tmp_path), [152, 153, 154], cat, bu) == 1
    failed = json.loads((tmp_path / 'bdsp-report.json').read_text())['failed']
    assert 'kind 154 is not in the game table' in failed['table'] and 'no Rare 1 row' in failed['bd0153'] and 'bd0152' not in failed


def test_a_bundle_a_form_borrows_its_picture_from_is_found_among_the_kinds_own_files(tmp_path):
    """UNOWN's letters name the first form's colour bundle only as an external of their materials: dependency_files finds the file of the
    kind (pmNNNN_*) whose head holds that bundle's CAB name, and no other (not a loaded one, not another kind's, not one with another CAB)."""
    base = tmp_path
    for sub in ('common', 'battle', 'field'):
        (base / sub).mkdir()
    cab = 'b81fb577323fd6e46fad6d221ca6cf3d'
    (base / 'common' / 'pm0201_11_00').write_bytes(b'UnityFS\0' + ('CAB-' + cab).encode() + b'\0' * 64)
    (base / 'common' / 'pm0201_12').write_bytes(b'UnityFS\0CAB-00000000000000000000000000000001\0')
    (base / 'common' / 'pm0202_11_00').write_bytes(('CAB-' + cab).encode())
    loaded = [str(base / 'common' / 'pm0201_12')]
    assert bu.dependency_files(str(base), 201, {'cab-' + cab}, loaded) == [str(base / 'common' / 'pm0201_11_00')]
    assert bu.dependency_files(str(base), 201, set(), loaded) == []
    assert bu.dependency_files(str(base), 201, {'cab-' + cab}, loaded + [str(base / 'common' / 'pm0201_11_00')]) == []


def test_a_female_models_clips_are_found_in_the_animation_folders_by_the_cabs_its_prefab_names(tmp_path):
    """The female prefab (pm0154_01_00) has no clip bundle under its own name; the male's `battle/animations/pm0154_00` holds the CAB the prefab names."""
    base = tmp_path
    for sub in ('common', 'battle', 'field', os.path.join('battle', 'animations'), os.path.join('field', 'animations')):
        (base / sub).mkdir(parents=True)
    cab = '18fc9210ed9cefee134e3e33a709c9e3'
    (base / 'battle' / 'animations' / 'pm0154_00').write_bytes(b'UnityFS\0CAB-' + cab.encode() + b'\0' * 32)
    (base / 'battle' / 'animations' / 'pm0155_00').write_bytes(b'UnityFS\0CAB-' + cab.encode())
    assert bu.dependency_files(str(base), 154, {'cab-' + cab}, []) == [str(base / 'battle' / 'animations' / 'pm0154_00')]


def test_a_prefabs_declared_dependencies_are_found_under_pokemon_database_or_dpr(tmp_path):
    """The (Depth) renderers' materials are in the shared `shaders` bundle, which the prefab names in its own AssetBundle m_Dependencies: the name
    is a path under AssetAssistant's `Pokemon Database` or `Dpr` folder; a name with no file there is not returned (the run then fails named)."""
    for rel in ('Pokemon Database/pokemons/common/pm0165_00', 'Dpr/shaders'):
        path = tmp_path.joinpath(*rel.split('/'))
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b'x')
    got = bu.declared_dependency_paths(str(tmp_path), ['pokemons/common/pm0165_00', 'pokemons/common/pm0165_00_00', 'shaders', 'shaders'])
    assert [os.path.relpath(p, str(tmp_path)).replace(os.sep, '/') for p in got] == ['Pokemon Database/pokemons/common/pm0165_00', 'Dpr/shaders']
