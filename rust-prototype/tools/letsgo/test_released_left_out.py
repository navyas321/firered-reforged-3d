"""A released room's plan may name a kind the room shipped with no piece for (left out then): today's rules choose it, as a kind it never had. Cerulean's gym and
the second house stopped on "the pinned file has no piece for its kind" the first time they were made again (rooms-4, 12-22)."""
import json
import os

import import_letsgo_rooms as rooms

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def test_a_kind_shipped_with_no_piece_is_not_held_to_the_pinned_file():
    with open(os.path.join(PROTO, 'room-plans-released.json'), encoding='utf-8') as f:
        released = json.load(f)['rooms']
    for room, kind in (('CeruleanCity_Gym', 'gym crest'), ('CeruleanCity_House2', 'rubble')):
        assert any(p['kind'] == kind for p in released[room]['plan']) and kind not in released[room].get('pieces', {}), (room, kind)
        assert not rooms.shipped_with(released[room], kind), (room, kind)
    # a kind that shipped with a piece stays pinned
    assert rooms.shipped_with(released['CeruleanCity_Gym'], 'gym statue')


def test_every_kind_of_every_released_rooms_plan_has_a_shipped_piece_or_a_maker():
    """Else the room stops when it is made again. A kind with a shipped piece is pinned; any other is chosen by today's rules, which need a way to make it."""
    load = lambda name: json.load(open(os.path.join(PROTO, name), encoding='utf-8'))
    released, plans, table, data = load('room-plans-released.json')['rooms'], load('room-plans.json')['rooms'], load('room-kinds.json'), load('rooms.json')
    bad = []
    for room, pin in released.items():
        for kind in sorted({p['kind'] for p in plans.get(room, []) + pin.get('plan', [])}):
            if rooms.shipped_with(pin, kind):
                continue
            info = rooms.scoped(table['kinds'].get(kind, {}), room)
            walk = kind.startswith('walked ')      # the walked furniture's kinds are made from their own table
            if not (walk or info.get('made') or info.get('piece') or info.get('letsgo') or info.get('none') or info.get('class') == 'structure'
                    or rooms.made_how_for(kind) or rooms.made_how(data, room, kind)):
                bad.append((room, kind))
    assert not bad, (len(bad), bad[:30])
