"""Which places a change of dress.json's shared tables makes again (2.2.9 made every place again for two new grounds only two places wear)."""
import json

import make_zone


def table(**ground_from):
    return dict(kinds={'cave': {}}, skins={}, cave_sets={'cave': 'cave'}, made=['cave'], views={'open': [32, 10.5]},
                ground_from=dict({'rock': {'from': 'r'}, 'sand': {'from': 's'}, 'ice': {'from': 'i', 'sheet': True}}, **ground_from))


def place(name, *kinds):
    return dict(zone=name, kind='cave', tileset='cave', floor_kinds={str(n): k for n, k in enumerate(kinds)})


SANDY, ICY = place('sandy', 'cave', 'sand'), place('icy', 'cave', 'thin_ice')


def again(tmp_path, monkeypatch, old, new, whole=False):
    """The names of the two places made again when `old`'s records meet `new`; `whole`: records hashed the way of 2.2.9."""
    path = tmp_path / 'dress.json'
    monkeypatch.setattr(make_zone, 'DRESS', str(path))
    path.write_text(json.dumps(old))
    then = {z['zone']: make_zone.dressed_of(z, whole=whole) for z in (SANDY, ICY)}
    path.write_text(json.dumps(new))
    return [z['zone'] for z in (SANDY, ICY) if make_zone.dress_stale(z, then[z['zone']])[1]]


def test_a_new_ground_neither_place_wears_makes_neither_again(tmp_path, monkeypatch):
    assert again(tmp_path, monkeypatch, table(), table(greystone={'from': 'g'})) == []


def test_a_changed_ground_one_place_wears_makes_that_one_again(tmp_path, monkeypatch):
    assert again(tmp_path, monkeypatch, table(), table(sand={'from': 'other'})) == ['sandy']


def test_a_ground_reached_through_another_kind_makes_the_place_that_reaches_it(tmp_path, monkeypatch):
    """Thin ice is laid from the row of `ice`; every made cave's mass wears `rock`."""
    assert again(tmp_path, monkeypatch, table(), table(ice={'from': 'other', 'sheet': True})) == ['icy']
    assert again(tmp_path, monkeypatch, table(), table(rock={'from': 'other'})) == ['sandy', 'icy']


def test_a_table_whose_reads_cannot_be_told_is_taken_whole(tmp_path, monkeypatch):
    assert again(tmp_path, monkeypatch, table(), dict(table(), views={'open': [33, 10.5]})) == ['sandy', 'icy']


def test_a_record_hashed_the_whole_way_is_kept_while_its_tables_stand(tmp_path, monkeypatch):
    assert again(tmp_path, monkeypatch, table(), table(), whole=True) == []
    assert again(tmp_path, monkeypatch, table(), dict(table(), skins={}), whole=True) == []
