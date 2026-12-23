"""Let's Go places both versions' things in one spot, each row marked with its version; the maker takes the Pikachu game's (D-1542)."""
from . import flat, madeup, source, spots

PIKACHU, EEVEE, NONE = 0xd08d191d5baee021, 0xf28734215c62915f, 0xcbf29ce484222645


def doll(name, mark):
    holder = {0: {**madeup.place(150, 150), 10: madeup.U64(mark)}, 11: name}
    return {0: holder}


def test_a_row_marked_for_the_eevee_game_is_left_out():
    b = madeup.buffer({2: [doll('a/pikachu.gfbmdl', PIKACHU), doll('a/eevee.gfbmdl', EEVEE), doll('a/table.gfbmdl', NONE), doll('a/flag.gfbmdl', 0x1234)]})
    record = flat.table(b, flat.u32(b, 0))
    rows = source.rows(b, record, 2)
    made = spots.spots('house', {2: rows}, (0.0, 0.0), 4, 4)
    assert [s['model'] for s in made] == ['pikachu.gfbmdl', 'table.gfbmdl', 'flag.gfbmdl']
    assert [s['id'] for s in made] == ['house:object:0', 'house:object:2', 'house:object:3'], 'an id still counts the row left out'
