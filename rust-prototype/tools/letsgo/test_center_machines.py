"""D-1285 (the owner, 2026-12-20: "the machinery picked in all pkmn centers is also wrong"): a Pokemon Center's healing machine is Let's Go's own,
the field kit's `pc_machine` (bin/archive/field/buildmodel.gfpak: its `machine` part, the animation pc_machine_l/r/s is the Center's heal clip), not
the nearest-sized part named "machine" of any room model. It was a two-unit slice of a ten-unit server rack of another building (t007r06): the
Center's room model has no machine part, the kind table offered the field kit only to the rock, so the rule's last place ("anywhere", nearest in
size) took the rack; four released Centers pinned it (RC-24) and eighteen hand rows copied it ("Cerulean's, in every Center").
The first tests read the tracked tables only (no game file); the last makes a Center from your own Let's Go files (FIRERED_LETSGO_ROMFS) and is skipped
without them.
usage: python -m pytest test_center_machines.py
"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.normpath(os.path.join(HERE, '..', '..'))
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
KIT_MACHINE = 'buildmodel/pc_machine'
RACK = 't007r06/t007r0601_00'


def load(name):
    with open(os.path.join(PROTO, name), encoding='utf-8') as f:
        return json.load(f)


def test_the_kind_table_names_the_field_kits_machine_for_the_healing_machine():
    kind = load('room-kinds.json')['kinds']['healing machine']
    assert kind['kit'] == ['buildmodel/pc_machine:machine'], kind
    assert rooms.kit_piece(kind['kit'][0]) == (KIT_MACHINE, 'machine')
    assert rooms.kit_piece('buildmodel/kairiki_rock') == ('buildmodel/kairiki_rock', None)


def test_a_kit_that_names_a_part_replaces_any_other_source_and_a_plain_kit_replaces_none():
    table = load('room-kinds.json')['kinds']
    assert rooms.kit_replaces(table['healing machine'], RACK + ':machine#1')
    assert rooms.kit_replaces(table['healing machine'], 't007r08/t007r0803_00:machine_anm_03')
    assert not rooms.kit_replaces(table['healing machine'], KIT_MACHINE + ':machine')
    # the rock names no part: the Power Plant's boulder and every kind without a kit are as they were
    assert not rooms.kit_replaces(table['rock'], 'r010r01/r010r0101_00:rock')
    assert not rooms.kit_replaces(table['PC'], 'r025r01/r025r0101_00:pc01_1+bm_desk02_1')


def test_no_hand_row_names_the_rack_for_a_healing_machine():
    """The eighteen rows that copied the rack into every Center are gone: a hand row would win over the rule."""
    table = load('room-kinds.json')['kinds']
    rows = [c for c in load('rooms.json')['corrections'] if c.get('piece') and rooms.kit_replaces(table['healing machine'], c['piece']) and c['piece'].startswith(RACK + ':machine#1')]
    assert rows == [], [(c['map'], c['at']) for c in rows]


def test_the_pins_the_rule_lets_go_are_the_four_released_centers_healing_machines_and_nothing_else():
    """A released room keeps what it shipped with (RC-24); the kit rule lets go only a pin of a kind that has a kit piece naming a part."""
    table = load('room-kinds.json')['kinds']
    pins = load('room-plans-released.json')['rooms']
    let_go = sorted((room, kind) for room, d in pins.items() for kind, p in d['pieces'].items() if rooms.kit_replaces(table[kind], p['source']))
    assert let_go == [(r, 'healing machine') for r in ('CeruleanCity_PokemonCenter_1F', 'PewterCity_PokemonCenter_1F', 'Route4_PokemonCenter_1F', 'ViridianCity_PokemonCenter_1F')], let_go


def test_every_center_with_a_healing_machine_in_its_plan_is_a_room_the_rule_changes():
    """The rooms whose made files change follow from the rule: every room whose plan lays a healing machine (the Centers' ground floors and
    the Trainer Tower lobby), and no other."""
    plans = load('room-plans.json')['rooms']
    laid = sorted(name for name, plan in plans.items() if any(p['kind'] == 'healing machine' for p in plan))
    assert [n for n in laid if n != 'TrainerTower_Lobby'] == sorted(n for n in laid if n.endswith('PokemonCenter_1F')) and len(laid) == 20, laid
    assert 'TrainerTower_Lobby' in laid


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
@pytest.mark.parametrize('name', ['CeruleanCity_PokemonCenter_1F', 'ViridianCity_PokemonCenter_1F', 'OneIsland_PokemonCenter_1F'])
def test_a_center_is_made_with_the_field_kits_healing_machine(tmp_path, name):
    assert not rooms.ONLY, 'FR3D_ONLY_ROOMS is not set for the tests'
    row = next(r for r in load('rooms.json')['rooms'] if r['map'] == name)
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    piece = made['rooms'][name]['pieces']['healing machine']
    assert piece['source'].startswith(KIT_MACHINE + ':'), piece['source']
    assert 'rack' not in piece['found'] and not piece['found'].startswith('pinned'), piece['found']
    assert piece.get('worst', 1.0) >= 0.5, piece


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
