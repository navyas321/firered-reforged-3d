"""0.20.0 stages of the Brilliant Diamond importer (bdsp_stages.py, and bdsp_import.finish) on made-up table rows and a made-up prefab.
No game file and no Unity package. Run: python -m pytest tools/letsgo/test_bdsp_stages.py"""
import json
import os
import sys
import types

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_clips as bc
import bdsp_measure as bm
import bdsp_import as bi
import bdsp_reader as br
import bdsp_stages as st
import import_letsgo_pokemon as lp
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
    rows = [dict(timing(152, Buturi01=12, Kick=20, BodyBlow=5), Cry=3, Guard=8, LandingFall=2, LandingFallEase=1), timing(153)]
    assert st.hit_frames(rows) == {(152, 0, 0): {'buturi01': 12, 'kick': 20, 'bodyblow': 5}}, 'Cry, Guard and the landing are no attack hits'
    with pytest.raises(st.TableError):
        st.hit_frames([dict(Kind=1)])


def test_a_timing_column_the_importer_does_not_know_is_an_error_not_skipped():
    with pytest.raises(st.TableError) as e:
        st.hit_frames([dict(timing(152, Kick=20), Stomp=11)])
    assert 'Stomp' in str(e.value)


def test_a_missing_attack_column_is_an_error_not_a_motion_without_a_hit():
    r = timing(152, Kick=20)
    del r['Peck']
    with pytest.raises(st.TableError) as e:
        st.hit_frames([r])
    assert 'Peck' in str(e.value)


def test_a_timing_column_that_holds_no_number_is_an_error_not_a_motion_without_a_hit():
    for bad in ('12', None, '', True):
        with pytest.raises(st.TableError) as e:
            st.hit_frames([timing(152, Kick=bad)])
        assert 'Kick' in str(e.value) and 'not a number' in str(e.value)
    assert st.hit_frames([timing(152, Kick=-1, Peck=0)]) == {(152, 0, 0): {'peck': 0}}, 'a negative number is no hit; a zero is one'


def test_a_kind_the_tables_do_not_hold_leaves_no_files_and_keeps_no_older_entry_of_it(tmp_path):
    """The tables are checked before a kind's files are written: a kind with no hit row fails with its folder never made, and the manifest of an
    earlier run keeps no entry whose files this run changed (a rerun into the same folder never meets a sha256 that is another run's)."""
    bu = made_up_bu(lambda r: tr.tiny_png())
    bu.read_motion_timing = lambda romfs: [timing(153, 0, Buturi01=7)]
    cat = [info(row(152)), info(row(152, 0, 0, 1)), info(row(153)), info(row(153, 0, 0, 1))]
    assert bi.finish('romfs', str(tmp_path), [152, 153], cat, bu, NO_BALLS) == 1
    failed = json.loads((tmp_path / 'bdsp-report.json').read_text())['failed']
    assert 'bd0152' in failed and 'bd0153' not in failed
    assert not (tmp_path / 'models' / 'bd0152').exists(), 'a kind the tables fail has no folder and no .glb written'
    assert (tmp_path / 'models' / 'bd0153').is_dir()


def test_a_kind_whose_height_cannot_be_measured_leaves_no_files_beside_an_older_entry(tmp_path, monkeypatch):
    """Nothing that can fail a kind comes after its files are on disk: the measure runs on a scratch copy, so a kind it fails has no folder
    (and an older run's manifest entry of it is never beside this run's files)."""
    def broken(path, clip='Idle'):
        raise bm.MeasureError('%s has no Idle clip' % path)
    monkeypatch.setattr(bm, 'own_height', broken)
    bu = made_up_bu(lambda r: tr.tiny_png())
    cat = [info(row(152)), info(row(152, 0, 0, 1))]
    assert bi.finish('romfs', str(tmp_path), [152], cat, bu, NO_BALLS) == 1
    failed = json.loads((tmp_path / 'bdsp-report.json').read_text())['failed']
    assert 'MeasureError' in failed['bd0152']
    assert not (tmp_path / 'models' / 'bd0152').exists()


def test_a_write_that_fails_halfway_leaves_the_old_folder_byte_for_byte(tmp_path):
    folder = tmp_path / 'models' / 'bd0152'
    folder.mkdir(parents=True)
    (folder / 'bd0152.glb').write_bytes(b'old normal')
    (folder / 'bd0152_rare.glb').write_bytes(b'old shiny')
    with pytest.raises(TypeError):      # the second file's data is no bytes: the write of it fails after the first was written
        st.put_folder(str(folder), {'bd0152.glb': b'new normal', 'bd0152_rare.glb': 'not bytes'})
    assert sorted(p.name for p in folder.parent.iterdir()) == ['bd0152'], 'no scratch folder is left beside it'
    assert (folder / 'bd0152.glb').read_bytes() == b'old normal' and (folder / 'bd0152_rare.glb').read_bytes() == b'old shiny'
    assert sorted(p.name for p in folder.iterdir()) == ['bd0152.glb', 'bd0152_rare.glb']
    st.put_folder(str(folder), {'bd0152.glb': b'new normal'})
    assert [(p.name, p.read_bytes()) for p in folder.iterdir()] == [('bd0152.glb', b'new normal')], 'a look this run drops is gone'
    assert sorted(p.name for p in folder.parent.iterdir()) == ['bd0152']


def test_a_run_that_died_between_the_two_moves_leaves_the_old_folder_to_be_put_back(tmp_path):
    folder = tmp_path / 'models' / 'bd0152'
    (tmp_path / 'models' / 'bd0152.old').mkdir(parents=True)
    (tmp_path / 'models' / 'bd0152.old' / 'bd0152.glb').write_bytes(b'only copy')
    with pytest.raises(TypeError):
        st.put_folder(str(folder), {'bd0152.glb': 'not bytes'})
    assert (folder / 'bd0152.glb').read_bytes() == b'only copy', 'the failing kind keeps the old folder'
    assert sorted(p.name for p in folder.parent.iterdir()) == ['bd0152']


def test_a_kind_that_fails_early_still_gets_the_folder_a_killed_run_left_as_old_back(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    bu.read_motion_timing = lambda romfs: [timing(153, 0, Buturi01=7)]      # no hit row for 152: it fails its table check
    (tmp_path / 'models' / 'bd0152.old').mkdir(parents=True)
    (tmp_path / 'models' / 'bd0152.old' / 'bd0152.glb').write_bytes(b'only copy')
    cat = [info(row(152)), info(row(152, 0, 0, 1))]
    assert bi.finish('romfs', str(tmp_path), [152], cat, bu, NO_BALLS) == 1
    assert (tmp_path / 'models' / 'bd0152' / 'bd0152.glb').read_bytes() == b'only copy'
    assert not (tmp_path / 'models' / 'bd0152.old').exists()


def test_a_look_an_earlier_run_made_and_this_run_drops_is_not_there_after_the_run(tmp_path):
    other = tr.tiny_png()[:-12] + b'\x00' * 12
    cat = [info(row(152)), info(row(152, 0, 0, 1))]
    bu = made_up_bu(lambda r: other if r['Rare'] else tr.tiny_png())
    assert bi.finish('romfs', str(tmp_path), [152], cat, bu, NO_BALLS) == 0
    folder = tmp_path / 'models' / 'bd0152'
    assert sorted(p.name for p in folder.iterdir()) == ['bd0152.glb', 'bd0152_shiny.glb'], 'the first run made a shiny look'
    bu = made_up_bu(lambda r: tr.tiny_png())      # now the shiny picture equals the normal one: the look is dropped
    assert bi.finish('romfs', str(tmp_path), [152], cat, bu, NO_BALLS) == 0
    assert sorted(p.name for p in folder.iterdir()) == ['bd0152.glb'], 'the dropped shiny look is not left behind'
    assert sorted(p.name for p in folder.parent.iterdir() if p.is_dir()) == ['bd0152']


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


# The seven balls' writer (bdsp_balls) reads the game's files: the kinds' tests give one that writes none.
NO_BALLS = types.SimpleNamespace(BALLS=[], write_balls=lambda romfs, models: ([], {}, {}))


def made_up_bu(png_of):
    """A stand-in for bdsp_unity: every row reads as the tests' made-up prefab, its colour picture chosen by the row's Rare."""
    def read_kind(romfs, r):
        sk = br.Skeleton(tr.prefab(), clip_origin_scale=(1.0, 1.0, 1.0))
        ibm = [[1, 0, 0, -0.5], [0, 1, 0, -1.0], [0, 0, 1, 0], [0, 0, 0, 1]]
        mesh = dict(name='Body', pos=[br.convert_vertex(v) for v in ((0, 0, 0), (1, 0, 0), (0, 1, 0))], nrm=[br.convert_vertex((0, 0, 1))] * 3,
                    uv=[(0, 1), (1, 1), (0, 0)], joints=[(0, 0, 0, 0)] * 3, weights=[(1.0, 0, 0, 0)] * 3, skin_nodes=[2], ibm=[ibm],
                    prims=[(br.convert_triangles([(0, 1, 2)]), 0)], hidden=False)
        mat = tr.material('Body', png_of(r), (br.GL_MIRROR, br.GL_REPEAT))
        clip = bc.Clip(tr.walk_clip())
        chosen = {role: ('ba20_buturi01' if role == 'Attack' else 'fi20_walk01', clip) for role in ('Idle', 'Walk', 'Run', 'Attack', 'Hurt')}
        rep = dict(missing_roles=['Faint'], materials=[dict(renderer='Body', material='Body', written='OPAQUE')],
                   undrawn_submeshes=['Body: submesh 1 has no material, so Unity does not draw it'])
        return sk, [mesh], [mat], chosen, rep
    return types.SimpleNamespace(read_kind=read_kind, read_motion_timing=lambda romfs: [timing(k, sex, Buturi01=7 + sex) for k in (152, 153) for sex in (0, 1)])


def test_the_finished_importer_writes_models_and_a_manifest_beside_letsgos(tmp_path):
    other = tr.tiny_png()[:-12] + b'\x00' * 12    # a different byte string; the glb only carries it
    cat = [dict(row(152), BattleScale=1.5, WalkSpeed=1.0, RunSpeed=3.0), dict(row(152, 0, 0, 1), BattleScale=1.5, WalkSpeed=1.0, RunSpeed=3.0),
           dict(row(153), BattleScale=1.0, WalkSpeed=1.0, RunSpeed=2.0), dict(row(153, 0, 0, 1), BattleScale=1.0, WalkSpeed=1.0, RunSpeed=2.0)]
    bu = made_up_bu(lambda r: other if (r['MonsNo'] == 152 and r['Rare']) else tr.tiny_png())
    models = tmp_path / 'models'
    models.mkdir()
    (models / 'slice-models.json').write_text(json.dumps([dict(key='pikachu', file='models/pikachu/pikachu.glb')]))
    assert bi.finish('romfs', str(tmp_path), [152, 153], cat, bu, NO_BALLS) == 0
    assert sorted(os.listdir(models / 'bd0152')) == ['bd0152.glb', 'bd0152_shiny.glb']
    assert os.listdir(models / 'bd0153') == ['bd0153.glb'], 'a shiny that is the normal is not kept'
    manifest = json.loads((models / 'slice-models.json').read_text())
    assert [e['key'] for e in manifest] == ['pikachu', 'bayleef', 'chikorita'], "Let's Go's entries are left as they were; the kinds by FireRed's keys"
    e = manifest[2]
    assert e['source'] == 'bdsp' and e['dex'] == 152 and e['shiny_file'] == 'models/bd0152/bd0152_shiny.glb' and 'shiny_sha256' in e
    assert e['bd_key'] == 'bd0152' and e['file'] == 'models/bd0152/bd0152.glb' and e['moves'] == 'walk' and 'form_of' not in e
    # BD-23: drawn at Let's Go's size for its own height, measured from the file written
    own = bm.own_height(str(models / 'bd0152' / 'bd0152.glb'))
    assert e['height'] == lp.drawn_height(own) and e['scale'] == round(lp.drawn_height(own) / round(own, 4), 5)
    rate = bc.Clip(tr.walk_clip()).rate
    assert e['attacks'] == [dict(clip='ba20_buturi01', kind='physical', hit_s=round(7 / rate, 4))], "Buturi01's hit frame (7) at the clip's rate"
    assert e['bd_scale'] == 1.5 and e['bd_run'] == 3.0 and e['missing_roles'] == ['Faint']
    assert e['clip_speed'][1] == 2.0, 'the walk clip travels 2 m in a second'
    assert 'shiny_file' not in manifest[1]
    report = json.loads((tmp_path / 'bdsp-report.json').read_text())
    assert report['written'] == 2 and report['failed'] == {}
    # every look's own lines reach the report: its materials, the submeshes Unity does not draw, the roles with no clip
    assert sorted(report['kinds']) == ['bd0152', 'bd0153'] and sorted(report['kinds']['bd0152']) == ['normal', 'shiny']
    look = report['kinds']['bd0152']['shiny']
    assert look == dict(bundle='pm0152_00_01', materials=[dict(renderer='Body', material='Body', written='OPAQUE')],
                        undrawn_submeshes=['Body: submesh 1 has no material, so Unity does not draw it'], missing_roles=['Faint'])


def test_a_bad_kind_is_listed_and_the_rest_go_on(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    good = bu.read_kind
    def read_kind(romfs, r):
        if r['MonsNo'] == 153:
            raise ValueError('no battle prefab')
        return good(romfs, r)
    bu.read_kind = read_kind
    cat = [info(row(152)), info(row(152, 0, 0, 1)), info(row(153)), info(row(153, 0, 0, 1))]
    assert bi.finish('romfs', str(tmp_path), [152, 153], cat, bu, NO_BALLS) == 1
    report = json.loads((tmp_path / 'bdsp-report.json').read_text())
    assert report['written'] == 1 and list(report['failed']) == ['bd0153']


def test_a_table_with_other_names_ends_the_run_naming_the_fields(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    with pytest.raises(st.TableError) as e:
        bi.finish('romfs', str(tmp_path), [152], [row(152)], bu, NO_BALLS)
    assert 'fields' in str(e.value)


def test_a_female_look_that_cannot_be_read_fails_that_kind_and_the_run(tmp_path, monkeypatch):
    monkeypatch.setattr(bi, 'FEMALE_LOOKS', True)      # the importer makes no female look by default (nothing uses it); the capability stays and is tested with it on
    bu = made_up_bu(lambda r: tr.tiny_png())
    good = bu.read_kind

    def read_kind(romfs, r):
        if int(r['Sex']) == 1:
            raise AttributeError("'NoneType' object has no attribute 'read'")
        return good(romfs, r)
    bu.read_kind = read_kind
    cat = [info(row(152)), info(row(152, 0, 0, 1)), info(row(152, 0, 1, 0, 'pm0152_01_00')), info(row(152, 0, 1, 1, 'pm0152_01_01'))]
    assert bi.finish('romfs', str(tmp_path), [152], cat, bu, NO_BALLS) == 1
    report = json.loads((tmp_path / 'bdsp-report.json').read_text())
    assert list(report['failed']) == ['bd0152'] and 'female' in report['failed']['bd0152'] and report['written'] == 0


def female_cat():
    return [info(row(152)), info(row(152, 0, 0, 1)), info(row(152, 0, 1, 0, 'pm0152_01_00')), info(row(152, 0, 1, 1, 'pm0152_01_01'))]


def test_a_female_look_takes_the_female_hit_row_even_when_its_model_is_the_males(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())       # every look is the same picture: the female model is dropped as identical to the male
    assert bi.finish('romfs', str(tmp_path), [152], female_cat(), bu, NO_BALLS) == 0
    e = json.loads((tmp_path / 'models' / 'slice-models.json').read_text())[0]
    assert 'female_file' not in e and e['hit_frames'] == {'buturi01': 7} and e['female_hit_frames'] == {'buturi01': 8}


def test_a_female_look_with_no_hit_row_of_its_own_fails_the_run(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    bu.read_motion_timing = lambda romfs: [timing(152, 0, Buturi01=7), timing(153, 0, Buturi01=7)]
    assert bi.finish('romfs', str(tmp_path), [152], female_cat(), bu, NO_BALLS) == 1
    report = json.loads((tmp_path / 'bdsp-report.json').read_text())
    assert 'female look' in report['failed']['bd0152']


def test_a_kind_asked_that_the_table_does_not_hold_fails_the_run_and_a_kind_with_no_shiny_row_fails_that_kind(tmp_path):
    bu = made_up_bu(lambda r: tr.tiny_png())
    cat = [info(row(152)), info(row(152, 0, 0, 1)), info(row(153))]
    assert bi.finish('romfs', str(tmp_path), [152, 153, 154], cat, bu, NO_BALLS) == 1
    failed = json.loads((tmp_path / 'bdsp-report.json').read_text())['failed']
    assert 'kind 154 is not in the game table' in failed['table'] and 'no Rare 1 row' in failed['bd0153'] and 'bd0152' not in failed


def test_a_bundle_a_form_borrows_its_picture_from_is_found_among_the_kinds_own_files(tmp_path):
    """UNOWN's letters name the first form's colour bundle only as an external of their materials: dependency_files finds the file of the
    kind (pmNNNN_*) that holds that bundle's CAB, and no other (not a loaded one, not another kind's, not one with another CAB)."""
    base = tmp_path
    for sub in ('common', 'battle', 'field'):
        (base / sub).mkdir()
    cab = 'cab-b81fb577323fd6e46fad6d221ca6cf3d'
    held = {base / 'common' / 'pm0201_11_00': {cab}, base / 'common' / 'pm0201_12': {'cab-00000000000000000000000000000001'},
            base / 'common' / 'pm0202_11_00': {cab}}
    for path in held:
        path.write_bytes(b'UnityFS')
    cabs_of = lambda path: held[type(base)(path)]
    loaded = [str(base / 'common' / 'pm0201_12')]
    assert bu.dependency_files(str(base), 201, {cab}, loaded, cabs_of) == [str(base / 'common' / 'pm0201_11_00')]
    assert bu.dependency_files(str(base), 201, set(), loaded, cabs_of) == []
    assert bu.dependency_files(str(base), 201, {cab}, loaded + [str(base / 'common' / 'pm0201_11_00')], cabs_of) == []


def test_a_female_models_clips_are_found_in_the_animation_folders_by_the_cabs_its_prefab_names(tmp_path):
    """The female prefab (pm0154_01_00) has no clip bundle under its own name; the male's `battle/animations/pm0154_00` holds the CAB the prefab names."""
    base = tmp_path
    for sub in ('common', 'battle', 'field', os.path.join('battle', 'animations'), os.path.join('field', 'animations')):
        (base / sub).mkdir(parents=True)
    cab = 'cab-18fc9210ed9cefee134e3e33a709c9e3'
    held = {base / 'battle' / 'animations' / 'pm0154_00': {cab}, base / 'battle' / 'animations' / 'pm0155_00': {cab}, base / 'common' / 'pm0154_00': {'cab-1'}}
    for path in held:
        path.write_bytes(b'UnityFS')
    got = bu.dependency_files(str(base), 154, {cab}, [], lambda path: held[type(base)(path)])
    assert got == [str(base / 'battle' / 'animations' / 'pm0154_00')]


def test_a_prefabs_declared_dependencies_are_found_under_pokemon_database_or_dpr(tmp_path):
    """The (Depth) renderers' materials are in the shared `shaders` bundle, which the prefab names in its own AssetBundle m_Dependencies: the name
    is a path under AssetAssistant's `Pokemon Database` or `Dpr` folder; a name with no file there is not returned (the run then fails named)."""
    for rel in ('Pokemon Database/pokemons/common/pm0165_00', 'Dpr/shaders'):
        path = tmp_path.joinpath(*rel.split('/'))
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b'x')
    got = bu.declared_dependency_paths(str(tmp_path), ['pokemons/common/pm0165_00', 'pokemons/common/pm0165_00_00', 'shaders', 'shaders'])
    assert [os.path.relpath(p, str(tmp_path)).replace(os.sep, '/') for p in got] == ['Pokemon Database/pokemons/common/pm0165_00', 'Dpr/shaders']


# ---- bdsp_unity's rules on plain inputs (the bundle-reading glue around them is the rule-19 run) ----

def test_unity_draws_submesh_i_with_material_i_and_never_repeats_one():
    assert bu.submesh_draws('Body', 2, 2) == ([0, 1], [])
    assert bu.submesh_draws('Body', 3, 2) == ([0, 1], ['Body: submesh 2 has no material, so Unity does not draw it'])
    with pytest.raises(ValueError) as e:
        bu.submesh_draws('Body', 2, 3)
    assert 'Body' in str(e.value) and '3 materials on 2 submeshes' in str(e.value)


def test_a_role_with_no_clip_is_looked_for_in_every_file_of_the_kind():
    names = {'battle/animations/pm0152_00': ['pm0152_00_00_ba10_waitA01'], 'field/animations/pm0152_00': ['pm0152_00_00_ba41_down01', 'pm0152_00_00_eye01']}
    own = {'pm0152_00_00'}
    assert bu.roles_in_files(names, ['Faint'], own) == {'Faint': 'field/animations/pm0152_00'}
    assert bu.roles_in_files(names, ['Land'], own) == {}, 'no file of the kind holds a landing: the role is missing in the game\'s own files'
    assert bu.roles_in_files({}, ['Faint'], own) == {}


def test_another_forms_clip_in_the_kinds_folders_is_not_this_models():
    names = {'common/pm0351_11': ['pm0351_11_00_kw01_wait01'], 'field/animations/pm0351_12': ['pm0351_12_00_ba41_down01']}
    assert bu.roles_in_files(names, ['FieldIdle'], {'pm0351_12_00'}) == {}, 'Castform form 0 keeps its own field idle: not form 1\'s'
    assert bu.roles_in_files(names, ['FieldIdle'], {'pm0351_11_00'}) == {'FieldIdle': 'common/pm0351_11'}
    assert bc.clip_owner('pm0351_12_00_ba41_down01') == 'pm0351_12_00'
    assert bc.clip_owner('pm0201_05_ba10_waitA01') == 'pm0201_05'
    with pytest.raises(bc.ClipError):
        bc.clip_owner('waitA01')


def test_a_visibility_node_is_read_at_the_idles_first_frame_and_one_the_idle_does_not_key_hides_nothing():
    trs = tr.prefab()
    trs[6] = dict(name='CusAnimVis_Feeler', parent=1, t=(-0.01, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1), children=[], go=60)
    trs[7] = dict(name='CusAnimVis_Flame', parent=1, t=(-0.01, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1), children=[], go=70)
    idle0 = {bc.crc_path('CusAnimVis_Flame'): dict(pos=(0.0, 0.0, 0.0))}
    assert bu.visibility_nodes(trs, idle0) == {'Flame': 0.0}, 'Feeler: at -0.01 in its own Transform, not keyed: GARDEVOIR is drawn whole'
    idle0[bc.crc_path('CusAnimVis_Feeler')] = dict(pos=(-0.01, 0.0, 0.0))
    assert bu.visibility_nodes(trs, idle0) == {'Feeler': -0.01, 'Flame': 0.0}
    trs[8] = dict(name='CusAnimVis_Tail', parent=2, t=(0, 0, 0), q=(0, 0, 0, 1), s=(1, 1, 1), children=[], go=80)
    with pytest.raises(ValueError) as e:
        bu.visibility_nodes(trs, idle0)
    assert 'Origin/CusAnimVis_Tail' in str(e.value)


def test_an_animated_material_property_rests_at_its_nodes_value_at_the_idles_first_frame():
    h = {p: bc.crc_path('CusAnimMat_Body_' + p) for p in ('C', 'A', 'E', 'S', 'L')}
    anim = {'ColorUVTranslate': (h['C'], (-0.5, 0.0), (0.0, 0.0, 0.0), 2), 'ConstantAlpha': (h['A'], (0.0, 0.0), (0.0, 0.0, 0.0), 0),
            'EmissionMaskVal': (h['E'], (0.0, 0.0), (0.0, 0.0, 0.0), 0), 'ColorUVScale': (h['S'], (0.0, 0.0), (0.0, 0.01, 0.0), 1),
            'Layer1OverLerpValue': (h['L'], (0.0, 0.0), (0.0, 0.0, 0.0), 0)}
    idle0 = {h['C']: dict(pos=(0.0, 0.005, 0.0)), h['A']: dict(pos=(-0.005, 0.0, 0.0)), h['L']: dict(pos=(-0.003, 0.0, 0.0))}
    got = bu.material_animation('Body', anim, idle0)
    assert got == {'ColorUVTranslate': (-0.5, 0.5), 'ConstantAlpha': 0.5, 'ColorUVScale': 1.0, 'Layer1OverLerpValue': 0.3}, \
        'the emission strength is not carried; the scale node the idle does not key rests at its own Transform'
    for bad in ({'Trans': (h['C'], (0, 0), (0, 0, 0), 1)}, {'ColorUVScale': (h['S'], (0, 0), (0.01, 0.01, 0.0), 1)},
                {'ColorUVScale': (h['S'], (0, 0), (0.0, 0.01, 0.0), 2)}):
        with pytest.raises(ValueError) as e:
            bu.material_animation('Body', bad, {})
        assert 'Body' in str(e.value)


def test_a_shaders_defaults_are_read_from_its_own_property_table():
    props = [dict(m_Name='_CullMode', m_Type=2, **{'m_DefValue[0]': 2.0, 'm_DefValue[1]': 0.0, 'm_DefValue[2]': 0.0, 'm_DefValue[3]': 0.0}),
             dict(m_Name='_ConstantAlpha', m_Type=3, **{'m_DefValue[0]': 1.0, 'm_DefValue[1]': 0.0, 'm_DefValue[2]': 32.0, 'm_DefValue[3]': 0.0}),
             dict(m_Name='_ConstantColorSd0', m_Type=0, **{'m_DefValue[0]': 0.0, 'm_DefValue[1]': 0.0, 'm_DefValue[2]': 0.0, 'm_DefValue[3]': 1.0}),
             dict(m_Name='_Col0Tex', m_Type=4, **{'m_DefValue[0]': 0.0, 'm_DefValue[1]': 0.0, 'm_DefValue[2]': 0.0, 'm_DefValue[3]': 0.0})]
    floats, colours = bu.shader_defaults(props)
    assert floats == {'_CullMode': 2.0, '_ConstantAlpha': 1.0}, 'a range\'s default is its first value, not its bounds'
    assert colours == {'_ConstantColorSd0': (0.0, 0.0, 0.0, 1.0)}


# ---- foot-slide-rate: the Brilliant Diamond importer measures its made models as Let's Go's importer does ----

def made_run_clip_glb(tmp_path, name='run.glb'):
    """A made model with a Run clip of FireRed-slow stride (1.0 m/s against a run of 7.47): the numbers of ariados' Run."""
    import test_stride_speed as ts
    p = str(tmp_path / name)
    ts.make_glb(p, ts.CYCLE, clip='Run')
    with open(p, 'rb') as f:
        return f.read()


def test_a_made_model_carries_its_stride_speed_and_a_slow_run_clip_its_rate_edge(tmp_path):
    got = st.measured_fields(made_run_clip_glb(tmp_path), 'bd0168')
    assert abs(got['stride_speed'][2] - 1.0) < 0.05 and got['stride_speed'][1] == 0.0, got
    assert abs(got['clip_rate'][2] - 7.47) < 0.02 and got['clip_rate'][:2] == [0.0, 0.0], got
    assert 'plant_start_s' in got


def test_the_manifest_entry_holds_what_was_measured_and_one_without_a_measure_holds_none(tmp_path):
    v = st.choose_variants([row(152)])[0]
    fields = st.measured_fields(made_run_clip_glb(tmp_path), 'bd0152')
    e = st.manifest_entry(v, {'normal': ('x', 'a')}, {'Idle': {}}, speed=dict(Idle=0.0, Walk=1.0, Run=2.0), measures=fields)
    assert e['stride_speed'] == fields['stride_speed'] and e['clip_rate'] == fields['clip_rate'] and e['plant_start_s'] == fields['plant_start_s'], e
    bare = st.manifest_entry(v, {'normal': ('x', 'a')}, {'Idle': {}}, speed=dict(Idle=0.0, Walk=1.0, Run=2.0))
    assert not {'stride_speed', 'clip_rate', 'plant_start_s', 'clip_warp'} & set(bare), 'an entry without a measure (the seven balls, an older run) holds none'


def test_a_model_whose_clips_cannot_be_read_is_made_without_the_fields_and_the_kind_is_not_failed():
    assert st.measured_fields(b'not a glb', 'bd0001') == {}


def test_the_importer_asks_for_the_measure_of_each_kind_it_makes():
    import inspect
    src = inspect.getsource(bi)
    assert 'st.measured_fields(' in src and 'measures=' in src, 'bdsp_import.py never measures the models it makes: no stride_speed, no clip_rate'
