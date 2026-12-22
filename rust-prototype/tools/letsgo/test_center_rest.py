"""D-1288 (the owner, 2026-12-20: "Replace all 3"): in every Pokemon Center the wall monitor behind the nurse, the first-aid box right of her and the two 2F
machines (the records machine and the wireless monitor) stop being other buildings' objects (a gym's flat monitor, a house's cabinet, a power plant's cabinet,
a laboratory's rack). What they are now (decided for the owner, DECISIONS 12-20 23:33):
- the monitor is the display part of the field kit's own healing machine (`buildmodel/pc_machine`, part `com_pc_display`, 4.18 x 2.2);
- the first-aid box: Let's Go has none by name in a Center or Mart model (and the kit's names are hashed): D-1288 drew nothing; the owner (12-21 16:15) reversed that, it is made by rule on its counter cell;
- the records machine and the wireless monitor are the PC on its desk the 1F PC is (r025r01 pc01_1 + bm_desk02_1).
The 1F PC does not change. Rooms that are not a Pokemon Center (the Harbours' monitors, the Trainer Tower lobby's box) are made as before.
The first tests read the tracked tables only (no game file); the last makes Centers from your own Let's Go files (FIRERED_LETSGO_ROMFS) and is skipped without.
usage: python -m pytest test_center_rest.py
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
PC_ON_DESK = 'r025r01/r025r0101_00:pc01_1+bm_desk02_1'
DISPLAY = 'buildmodel/pc_machine:com_pc_display'
SCOPED_KINDS = ('monitor', 'first-aid box', 'records machine', 'wireless monitor')


def load(name):
    with open(os.path.join(PROTO, name), encoding='utf-8') as f:
        return json.load(f)


def centers():
    return sorted(n for n in load('room-plans.json')['rooms'] if 'PokemonCenter' in n)


def test_a_centers_monitor_is_the_display_of_the_kits_healing_machine_and_a_harbours_is_not():
    monitor = load('room-kinds.json')['kinds']['monitor']
    assert rooms.scoped(monitor, 'ViridianCity_PokemonCenter_1F')['kit'] == [DISPLAY]
    assert rooms.scoped(monitor, 'ViridianCity_PokemonCenter_1F')['letsgo'] == monitor['letsgo'], 'the words stay: the kit part is added to them'
    assert 'kit' not in rooms.scoped(monitor, 'OneIsland_Harbor') and 'in' not in rooms.scoped(monitor, 'OneIsland_Harbor')
    assert rooms.kit_piece(DISPLAY) == ('buildmodel/pc_machine', 'com_pc_display')
    assert rooms.kit_replaces(rooms.scoped(monitor, 'ViridianCity_PokemonCenter_1F'), 't009gym/t009gym01_00:monitor')
    assert not rooms.kit_replaces(rooms.scoped(monitor, 'OneIsland_Harbor'), 't009gym/t009gym01_00:monitor')


def test_a_centers_and_a_trainer_towers_first_aid_box_is_made_by_rule():
    box = load('room-kinds.json')['kinds']['first-aid box']
    assert rooms.scoped(box, 'PewterCity_PokemonCenter_1F').get('made') == 'firstaid'
    assert rooms.scoped(box, 'TrainerTower_Lobby').get('made') == 'firstaid'
    assert not rooms.scoped(box, 'PewterCity_PokemonCenter_1F').get('none')


def test_the_2f_machines_are_the_pc_on_its_desk_in_every_center_and_nowhere_else():
    kinds = load('room-kinds.json')['kinds']
    for kind in ('records machine', 'wireless monitor'):
        assert rooms.scoped(kinds[kind], 'CeruleanCity_PokemonCenter_2F')['piece'] == PC_ON_DESK, kind
        assert 'piece' not in rooms.scoped(kinds[kind], 'IndigoPlateau_2F'), kind


def test_the_1f_pc_on_its_desk_does_not_change():
    pc = load('room-kinds.json')['kinds']['PC']
    assert rooms.scoped(pc, 'ViridianCity_PokemonCenter_1F') is pc
    released = load('room-plans-released.json')['rooms']
    assert {released[n]['pieces']['PC']['source'] for n in released if 'PokemonCenter' in n} == {PC_ON_DESK}


def test_every_center_lays_the_scoped_kinds_and_no_other_room_is_scoped():
    """The rooms whose made files change follow from the rule: every Pokemon Center, 1F and 2F (38 of them), and no room that is not one."""
    plans = load('room-plans.json')['rooms']
    kinds = load('room-kinds.json')['kinds']
    names = centers()
    assert len(names) == 38 and sum(n.endswith('_1F') for n in names) == 19 and sum(n.endswith('_2F') for n in names) == 19, len(names)
    for n in names:
        laid = {p['kind'] for p in plans[n]}
        assert laid & set(SCOPED_KINDS), n
        for kind in laid & set(SCOPED_KINDS):
            assert rooms.scoped(kinds[kind], n) is not kinds[kind] and 'in' not in rooms.scoped(kinds[kind], n), (n, kind)
    for n, plan in plans.items():
        if 'PokemonCenter' in n:
            continue
        for kind in {p['kind'] for p in plan} & set(SCOPED_KINDS):
            if kind == 'first-aid box' and n.startswith('TrainerTower'):
                continue      # made by rule there too (the lobby's box), kp-room-furniture
            assert rooms.scoped(kinds[kind], n) == {k: v for k, v in kinds[kind].items() if k != 'in'}, (n, kind)


def test_the_four_released_centers_let_go_their_other_buildings_monitor_and_box():
    """A released room keeps what it shipped with (RC-24), except a piece the rule now replaces: the monitor of the Saffron gym and the cabinet that were
    pinned in the four Centers released with them."""
    kinds = load('room-kinds.json')['kinds']
    pins = load('room-plans-released.json')['rooms']
    let_go = sorted((room, kind) for room, d in pins.items() if 'PokemonCenter' in room for kind, p in d['pieces'].items()
                    if kind in SCOPED_KINDS and (rooms.kit_replaces(rooms.scoped(kinds[kind], room), p['source']) or rooms.scoped(kinds[kind], room).get('made') == 'firstaid'))
    assert let_go == sorted((r, k) for r in ('CeruleanCity_PokemonCenter_1F', 'PewterCity_PokemonCenter_1F', 'Route4_PokemonCenter_1F', 'ViridianCity_PokemonCenter_1F')
                            for k in ('monitor', 'first-aid box')), let_go


def test_no_hand_row_copies_an_old_piece_into_a_center_for_these_kinds():
    old = ('t009gym/t009gym01_00:monitor', 't005r03/t005r0302_00:box02_00#5', 't007r06/t007r0601_00:machine#0', 'r010r01/r010r0101_00:machine_c#2')
    rows = [c for c in load('rooms.json')['corrections'] if 'PokemonCenter' in c['map'] and c.get('piece', '').startswith(old)]
    assert rows == [], [(c['map'], c['at']) for c in rows]


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_a_center_is_made_with_the_kits_display_a_made_first_aid_box_and_the_pc_for_its_2f_machines(tmp_path):
    assert not rooms.ONLY, 'FR3D_ONLY_ROOMS is not set for the tests'
    want = ['ViridianCity_PokemonCenter_1F', 'ViridianCity_PokemonCenter_2F']
    rows = [r for r in load('rooms.json')['rooms'] if r['map'] in want]
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, rows, log=lambda *a: None)['rooms']
    one, two = made[want[0]]['pieces'], made[want[1]]['pieces']
    assert one['monitor']['source'].startswith('buildmodel/pc_machine:com_pc_display'), one['monitor']
    assert one['first-aid box']['source'] == 'made:firstaid', one.get('first-aid box')
    assert one['PC']['source'] == PC_ON_DESK, one['PC']
    for kind in ('records machine', 'wireless monitor'):
        assert two[kind]['source'].startswith(PC_ON_DESK.split('+')[0]), (kind, two[kind])   # the desk is shared with the kind its base goes with (RC-13a)


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
