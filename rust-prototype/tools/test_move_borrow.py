"""tools/move_borrow.json (reports/moves-140.md): the moves of the five looks most moves shared each call a FireRed animation in their own colour."""
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GROUPS = {
    'leaves': 'BULLET_SEED SWEET_SCENT GRASSY_TERRAIN HEAL_PULSE LEAFAGE PETAL_BLIZZARD SEED_BOMB STRENGTH_SAP',
    'sparkles': 'COSMIC_POWER DETECT MOONLIGHT MORNING_SUN SCARY_FACE SUNNY_DAY SYNTHESIS WISH',
    'needle': 'SPIKES AURORA_VEIL QUICK_GUARD STICKY_WEB TAILWIND TOXIC_SPIKES WIDE_GUARD',
    'notes': 'ACUPRESSURE AFTER_YOU ENTRAINMENT REFLECT_TYPE SIMPLE_BEAM SOAK WORRY_SEED',
    'slash': 'AIR_CUTTER FURY_CUTTER BUG_BITE DISCHARGE FELL_STINGER LUNGE',
}


def load(name):
    return json.loads((ROOT / name).read_text(encoding='utf-8'))


class Borrowed(unittest.TestCase):
    def test_no_two_of_a_group_call_one_animation_in_one_colour_and_the_made_rows_wear_it(self):
        table, rows = load('tools/move_borrow.json')['moves'], load('move-looks.json')['moves']
        for group, names in GROUPS.items():
            ids = ['MOVE_' + n for n in names.split()]
            seen = {(table[m].get('like', m), tuple(table[m]['rgb'])) for m in ids}
            self.assertEqual(len(seen), len(ids), group)
            self.assertEqual(len({json.dumps(rows[m]['parts'], sort_keys=True) for m in ids}), len(ids), group)
            for m in ids:
                self.assertEqual(rows[m].get('like'), table[m].get('like'), m)
                for q in rows[m]['parts']:
                    colour = q['rgb'] if q['kind'] == 'mesh' else q['ramp'][1]
                    self.assertEqual(colour, table[m]['rgb'], m)


if __name__ == '__main__':
    unittest.main()
