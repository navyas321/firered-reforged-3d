"""BD-23 (0.20.0, the Brilliant Diamond importer switched on): the manifest names each look by the key the game draws it by.
bdsp_kind_keys.json is the build's own data/core.json read for 152 to 386 (each species' national number `dex`, its SPECIES_ id, the one key
rule battle::kind_key_of); the forms are fr_forms.rs's keys. CI builds data/core.json before these tests; without it the table check skips."""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import bdsp_stages as st  # noqa: E402
import game_data  # noqa: E402

CORE = game_data.data_file('core.json', os.path.join(HERE, '..', '..'))


def kind_key_of(species):
    """battle.rs kind_key_of: lower case, no ' or ., space and - to _."""
    return species.lower().replace("'", '').replace('.', '').replace(' ', '_').replace('-', '_')


@pytest.mark.skipif(not os.path.exists(CORE), reason='data/core.json is not built')
def test_every_kind_152_to_386_has_the_key_the_game_draws_it_by():
    core = json.load(open(CORE, encoding='utf-8'))
    name_of = {v: k[len('SPECIES_'):] for k, v in core['ids'].items() if k.startswith('SPECIES_')}
    want = {}
    for sid, s in core['species'].items():
        if 152 <= (s.get('dex') or 0) <= 386:
            assert s['dex'] not in want, 'two species of national number %d' % s['dex']
            want[s['dex']] = kind_key_of(name_of[int(sid)])
    assert sorted(want) == list(range(152, 387))
    assert st.GAME_KEYS == want


def test_the_forms_take_the_keys_fr_forms_draws_them_by():
    assert st.game_key(152) == 'chikorita' and st.game_key(250) == 'ho_oh' and st.game_key(233) == 'porygon2'
    assert [st.game_key(201, f) for f in (0, 1, 25, 26, 27)] == ['unown', 'unown_b', 'unown_z', 'unown_exclamation', 'unown_question']
    assert [st.game_key(351, f) for f in range(4)] == ['castform', 'castform_sunny', 'castform_rainy', 'castform_snowy']
    assert [st.game_key(386, f) for f in range(4)] == ['deoxys', 'deoxys_attack', 'deoxys_defense', 'deoxys_speed']
    with pytest.raises(st.TableError, match='kind 151 has no FireRed key'):
        st.game_key(151)
    with pytest.raises(st.TableError, match='kind 201 form 28 has no key'):
        st.game_key(201, 28)
    with pytest.raises(st.TableError, match='kind 152 form 1 has no key'):
        st.game_key(152, 1)


def test_a_form_names_its_kind_so_the_kinds_number_finds_the_plain_look():
    v = dict(key='bd0201_f05', kind=201, form=5)
    e = st.manifest_entry(v, {'normal': ('x', 'a')}, {'Idle': {'seconds': 1.0}}, speed={'Idle': 0.0, 'Walk': 0.0, 'Run': 0.0})
    assert (e['key'], e['bd_key'], e['form_of'], e['file'], e['moves']) == ('unown_f', 'bd0201_f05', 'unown', 'models/bd0201_f05/bd0201_f05.glb', 'hop')
