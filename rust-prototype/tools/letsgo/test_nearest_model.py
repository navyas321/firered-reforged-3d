"""Rule N4 of the rooms (reports/rooms-one-by-one-1222.md): a stand-in is the nearest room of its kind: among those that hold the most of the plan's kinds, the
nearest in floor size. A row of rooms.json that names another says `why` and is kept."""
import own_room

MODELS = {'small': ((6, 6), {'counter'}), 'big': ((12, 8), {'counter'})}


def test_a_stand_in_names_the_nearest_model_of_its_kind():
    assert own_room.nearest_model((7, 6), {'counter'}, MODELS) == 'small'
    assert own_room.nearest_model((7, 6), {'counter'}, dict(MODELS, small=((6, 6), set()))) == 'big', 'only the big one holds the counter'
    assert own_room.nearest_model((11, 8), {'counter'}, MODELS) == 'big'
    assert own_room.nearest_model((7, 6), {'bed'}, MODELS) == 'small', 'none holds it: by size'
    assert own_room.nearest_model((7, 6), {'counter'}, {}) is None


def test_a_row_that_says_why_is_kept():
    assert own_room.stand_in(dict(letsgo='big', why='its picture'), (7, 6), {'counter'}, MODELS) == 'big'
    assert own_room.stand_in(dict(letsgo='big'), (7, 6), {'counter'}, MODELS) == 'small'
