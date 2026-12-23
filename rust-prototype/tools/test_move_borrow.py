"""tools/move_borrow.json (reports/moves-140.md): the later moves of the looks most moves shared each call a FireRed animation in their own colour."""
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
    'glow': 'BULLDOZE COIL FLASH_CANNON ORIGIN_PULSE PRECIPICE_BLADES PSYSHOCK SHED_TAIL STORED_POWER AUTOTOMIZE ALLY_SWITCH TWIN_BEAM',
    'splat': 'BRAVE_BIRD DRAGON_ASCENT DUAL_WINGBEAT LAST_RESORT HYPER_DRILL RAGING_BULL GIGA_IMPACT ROCK_CLIMB',
    'ring': 'NOBLE_ROAR PLAY_NICE POWER_TRICK TEARFUL_LOOK BOOMBURST',
    'notes+splat': 'ELECTRO_BALL FAIRY_WIND FINAL_GAMBIT PLUCK SMART_STRIKE VACUUM_WAVE ACROBATICS IRON_HEAD GRASS_KNOT',
    'fang+splat': 'AQUA_JET GYRO_BALL HEAVY_SLAM PAYBACK ASSURANCE THROAT_CHOP FOUL_PLAY',
    'slash again': 'BULLET_PUNCH COTTON_GUARD DAZZLING_GLEAM HONE_CLAWS NASTY_PLOT ROCK_POLISH SHELL_SMASH U_TURN WORK_UP X_SCISSOR',
    'beam': 'BUG_BUZZ ENERGY_BALL FOCUS_BLAST FREEZE_DRY FROST_BREATH LEAF_STORM',
    'dust': 'EERIE_IMPULSE FLING INCINERATE LAVA_PLUME METAL_BURST TOXIC_THREAD',
    'orb_arc': 'GUARD_SPLIT GUARD_SWAP HEX POWER_SPLIT POWER_SWAP PSYCHO_SHIFT',
    'flame': 'DRACO_METEOR DRAGON_PULSE DRAGON_RUSH INFERNO MYSTICAL_FIRE',
    'fist again': 'COMEUPPANCE PHANTOM_FORCE POWER_UP_PUNCH RAGE_FIST SHADOW_CLAW',
    'air and night': 'AIR_SLASH HURRICANE NIGHT_SLASH SUCKER_PUNCH',
    'homing': 'CELEBRATE COPYCAT EARTH_POWER ROUND',
    'ground rush': 'DRILL_RUN HEADLONG_RUSH HIGH_HORSEPOWER STOMPING_TANTRUM',
    'notes again': 'FLOWER_SHIELD LASER_FOCUS RAGE_POWDER VENOM_DRENCH',
    'rooms': 'GRAVITY MAGIC_ROOM TRICK_ROOM WONDER_ROOM',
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


class OwnLook(unittest.TestCase):
    def test_no_two_later_moves_call_one_animation_in_one_colour(self):
        rows = load('move-looks.json')['moves']
        seen = {}
        for move, row in rows.items():
            if row.get('like'):
                first = row['parts'][0]
                seen.setdefault((row['like'], json.dumps(first.get('rgb') or first.get('ramp', [0, 0])[1])), []).append(move)
        left = [m for moves in seen.values() if len(moves) > 1 for m in moves]
        self.assertEqual(left, [])


if __name__ == '__main__':
    unittest.main()
