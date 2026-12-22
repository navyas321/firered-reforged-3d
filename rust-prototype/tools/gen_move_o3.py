"""0.26.0 step O3 (design MOVES-animation-overhaul.md MO-6, MO-7, MO-8, MO-17, MO-28): what a move says about BODIES, from data only.

* the pairing of the 182 added moves with the FireRed move nearest to them (the pairing the sounds already use: data/move-sounds.json), so an
  added move starts from that move's script facts and is changed by rule until the no-twins check (MO-4) and the family check (MO-5) pass;
* the part of the user's body that strikes (MO-7): tail, horn, foot (the key `kick`), jaw (`bite`), wing, from the move's name where its flags
  say nothing; the model's own clip for it is used where the Let's Go pack has one (ML-16), else today's class clip, exactly as before;
* the seven answers of the target (MO-8): pushed, lifted, spun, pressed, shaken, stiff, pulled, read from FireRed's own script names for the
  target (AnimTask names and sprite templates in move-facts.json), the type's own where the script has none.

Only names are read (MO-36 to MO-40). Written into move-looks.json by tools/gen_move_looks.py, never by hand.
"""
import json
import pathlib

# The user's striking part (MO-7). A word of the move's name decides; the flags (bite, punch, slicing) already ruled in gen_move_looks.
STRIKE_WORDS = (
    ('bite', ('BITE', 'FANG', 'CRUNCH', 'JAW', 'LICK', 'LEECH_LIFE', 'FISHIOUS', 'CLAMP', 'LUNGE')),
    ('tail', ('TAIL', 'MOVE_SLAM', 'WHIP')),
    ('horn', ('HORN', 'PECK', 'FURY_ATTACK', 'HEADBUTT', 'HEAD_', 'IRON_HEAD', 'SKULL_BASH', 'GORE', 'TWINEEDLE', 'PIN_MISSILE', 'POISON_STING', 'DRILL', 'SMART_STRIKE', 'SPIKE', 'POISON_JAB', 'STINGER', 'PLUCK')),
    ('wing', ('WING', 'AERIAL_ACE', 'ACROBATICS', 'MOVE_FLY', 'BRAVE_BIRD', 'SKY_DROP', 'DRAGON_ASCENT')),
    ('kick', ('KICK', 'STOMP', 'TRAMPLE', 'SWEEP', 'STEAMROLLER', 'BULLDOZE', 'RAPID_SPIN', 'MUD_SHOT')),
    ('slice', ('CLAW', 'SCRATCH', 'SWIPE')),
    ('punch', ('CHOP', 'BRICK_BREAK', 'FORCE_PALM', 'ARM_THRUST', 'NEEDLE_ARM', 'DOUBLE_SLAP', 'MOVE_POUND', 'HAMMER', 'ROCK_SMASH', 'CLOSE_COMBAT')),
)
STRIKE_ONLY_PHYSICAL = True


def strike_of(mid, current, category):
    """The motion key of a move: its flags' key when it has one, else the part its name says (physical moves only), else `plain`."""
    if current != 'plain':
        return current
    if category != 'Physical':
        return current
    for key, words in STRIKE_WORDS:
        if any(w in mid for w in words):
            return key
    return current


ANSWERS = ('pushed', 'lifted', 'spun', 'pressed', 'shaken', 'stiff', 'pulled')
# FireRed's own tasks on the target, in the order they win (the first a script has). The plain hit shake (ShakeMon, ShakeMon2) is the engine's
# own on every hit and says nothing.
BY_TASK = (
    ('lifted', ('AnimTask_StretchTargetUp',)),
    ('spun', ('AnimTask_RotateMonSpriteToSide', 'AnimTask_RotateMonToSideAndRestore')),
    ('pressed', ('AnimTask_ScaleMonAndRestore', 'AnimTask_ShakeAndSinkMon', 'AnimTask_SquishAndSweatDroplets', 'AnimTask_GrowAndShrink')),
    ('shaken', ('AnimTask_ShakeMonInPlace', 'AnimTask_SwayMon', 'AnimTask_HorizontalShake', 'AnimTask_ShakeTargetInPattern',
                'AnimTask_TranslateMonEllipticalRespectSide', 'AnimTask_TranslateMonElliptical', 'AnimTask_RockMonBackAndForth',
                'AnimTask_ThrashMoveMonHorizontal', 'AnimTask_ThrashMoveMonVertical')),
    ('pushed', ('AnimTask_SlideOffScreen',)),
)
# Where the script says nothing: by the type's own nature.
BY_TYPE = {'ELECTRIC': 'stiff', 'ICE': 'stiff', 'PSYCHIC': 'lifted', 'FLYING': 'lifted', 'FAIRY': 'spun', 'GHOST': 'shaken', 'POISON': 'shaken',
           'BUG': 'shaken', 'FIRE': 'shaken', 'ROCK': 'pressed', 'GROUND': 'pressed', 'STEEL': 'pressed', 'GRASS': 'shaken'}
DRAIN_WORDS = ('DRAIN', 'ABSORB', 'LEECH', 'SYPHON', 'SIPHON')


def answer_of(mid, fact, recipe, typ):
    """MO-8: which of the seven answers the target gives to this move."""
    if recipe == 'drain' or any(w in mid for w in DRAIN_WORDS):
        return 'pulled'
    seen = set(fact['all_tasks']) | set(fact['all_templates'])
    for word, names in BY_TASK:
        if any(n in seen for n in names):
            return word
    if recipe == 'bind':
        return 'stiff'
    return BY_TYPE.get(typ, 'pushed')


def borrowed(root=pathlib.Path(__file__).resolve().parents[1]):
    """tools/move_borrow.json's rows, the table move_sounds.py pairs by."""
    return json.loads((root / 'tools/move_borrow.json').read_text(encoding='utf-8'))['moves']


def pairs(root):
    """{added move: the FireRed move nearest to it} from the sounds data (the one pairing: none is made here)."""
    sounds = json.loads((root / 'data/move-sounds.json').read_text(encoding='utf-8'))['moves']
    return {mid: e['like'] for mid, e in sounds.items() if e.get('source') == 'pairing'}
