"""No piece a furnished room wears is shrunk under 60 in 100 on either axis: a long counter pressed into two cells reads as a bare plate,
a wide window as a stripe. A row takes a piece whose own size fits its cells, or lays a shorter one in lengths."""
import json

from . import make_zone

LEAST = 0.6
# (the zone, the part) -> its own (x, z) size in cells, read once from the game's files (make_zone.Pieces.part); a new row's part is read so
# and written here
SIZES = {
    ('r025r0101', 'bm_desk02_1'): (1.76, 0.94), ('t009r0103', 'stand1'): (0.69, 0.68), ('r025r0101', 'pc01_1|bm_desk02_1'): (1.76, 0.94), ('r025r0101', 'chair08_1'): (0.77, 0.91), ('r025r0101', 'desk02_1'): (1.76, 0.94),
    ('r025r0101', 'machine01'): (1.07, 0.53), ('r025r0101', 'pc01_'): (1.28, 0.92), ('r025r0101', 'plant01'): (0.92, 0.79),
    ('r025r0101', 'sofa_set'): (1.10, 2.53), ('r005r0101', 'chair05_01'): (0.51, 0.50), ('t002r0201', 'bm_chair02_4'): (0.58, 0.53),
    ('t002r0201', 'bm_chair02_1'): (0.58, 0.52), ('s001r0101', 'wall_moniter4'): (1.40, 0.0), ('t001r0101', 'bm_shelf05'): (0.69, 0.76),
    ('t001r0101', 'bm_table03'): (1.60, 1.60), ('t001r0101', 'icebox01'): (0.78, 0.98), ('t001r0101', 'kitchen01'): (0.92, 2.75),
    ('t001r0101', 'picture01'): (0.85, 0.0), ('t001r0201', 'bm_shelf06'): (1.95, 0.75), ('t001r0201', 'lamp01'): (0.50, 0.50),
    ('t005r0101', 'box01_1'): (0.68, 0.51), ('t007r0401', 'door01_t007r0401'): (0.09, 1.0), ('t007r0601', 'bm_counter02_1'): (7.01, 2.24),
    ('t007r0601', 'poster_01'): (0.66, 0.0), ('t007r0601', 'poster_02'): (0.64, 0.0), ('t007r0601', 'table1'): (1.32, 1.90),
    ('four_island_mart', 'counter_01'): (0.80, 2.80), ('t004r0101', 'window05_01'): (0.0, 0.81), ('t001r0102', 'floor_stairs'): (1.50, 1.50),
    ('t007r0801', 'stairs_01_02_001|stairs_01_02_003'): (2.79, 2.50), ('t011r0501', 'statue01_02'): (0.71, 0.66),
    ('t001r0101', 'shelf03'): (1.50, 0.65), ('t001r0201', 'shelf05_1'): (0.76, 0.69), ('t008r0101', 'shelf05_7'): (1.90, 0.64), ('t007r0701', 'bm_shelf01'): (1.82, 0.60),
    ('t001r0102', 'bm_bed01'): (1.32, 2.21),
    # the room holds no such part: a row that names it stands nothing
    ('t009r0201', 'statue01'): (),
    # the wide ones: they fit few rows or none
    ('t007r0601', 'bm_counter01_1'): (0.63, 11.00), ('t007r0601', 'window_00_'): (0.06, 2.79),
    ('t011r0402', 'stairsup_1'): (3.41, 5.65), ('t011r0402', 'stairsdown_1'): (3.40, 6.01),
}


def test_no_furnished_piece_is_shrunk_under_sixty_in_a_hundred():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        furnishing = json.load(f)['furnished']
    under, unknown = [], []
    for room, rows in furnishing.items():
        if isinstance(rows, str):
            continue
        for row in rows:
            part = row.get('part')
            if 'rule' in row or not isinstance(part, str):
                continue
            own = SIZES.get((row['from'], part))
            if own is None:
                unknown.append((room, row['from'], part))
                continue
            if not own:
                unknown.append((room, row['from'], part, 'the room holds no such part'))
                continue
            _, _, w, d = row['cells']
            turn = row.get('turn', 0)
            wide, deep = ((99 if row.get('wall') else d), w) if turn in (90, 270) else (w, (99 if row.get('wall') else d))
            fit = min(min(1, have / size) if size > 0.01 else 1 for have, size in zip((wide, deep), own))
            if fit < LEAST:
                under.append((room, part, row['cells'], round(fit, 3)))
    assert not unknown, '%d rows with no size or no part: %s' % (len(unknown), unknown[:5])
    assert not under, '%d rows: %s' % (len(under), under[:6])
