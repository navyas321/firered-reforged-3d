"""0.26.0 step O1 (design MOVES-animation-overhaul.md MO-2, MO-3, MO-5): writes move-parts.json, the PARTS TABLE: ONE row for
each of FireRed's effect pictures (sprite templates, 322 as the decompilation's scripts name them), saying what ONE of our own 3D
parts stands for it: a kit mesh shape (sphere, cone, ring, streak, cylinder, slash, glow) or an emitter's kit picture (puff, spark,
drop, leaf, shard, ring, streak, soft), the path it takes, its size and how long it lives. A part is data, not code (MO-2); a picture
that FireRed draws flat (a fist, a five-armed fire sign) becomes a solid shape or a set of streams, never FireRed's picture (MO-3).
Only names are read from FireRed's scripts (tools/move_facts.py); no picture of any game is copied.

    python -I tools/build_move_parts.py [decomp dir] [out file]    (defaults: reference/pokefirered, move-parts.json)

The row of a template comes from the FIRST rule of RULES that matches its name (a rule says a FORM of FORMS), then the modifiers its
name carries (Small, Big, Falling, Spiral, ...) change the form's numbers. The output is checked in and never edited by hand.
The names the tasks and the body of a mon use (a palette blend, a slide, a shake) have no part: they are the stage's and the body's
own (tools/move_tasks.py), kind "stage" or "body".
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import move_facts as mf

ROOT = Path(__file__).resolve().parents[1]

# A path is where a part goes: `travel` (the user to the target, straight), `arc` (thrown), `homing` (swings in), `at_target`,
# `at_user`, `rise` (up from where it is), `fall` (down onto the target from above), `orbit` (round the place: several copies),
# `mid`, `inward` (gathers in to the user), `scatter` (thrown every way from the target).
FORMS = {
    # meshes (shape from the kit)
    'orb':       dict(kind='mesh', shape='sphere', path='travel', r=0.17, life=16, white=0.35),
    'orb_arc':   dict(kind='mesh', shape='sphere', path='arc', r=0.16, life=22, white=0.3),
    'orb_homing': dict(kind='mesh', shape='glow', path='homing', r=0.2, life=24, white=0.4),
    'orb_big':   dict(kind='mesh', shape='sphere', path='travel', r=0.32, life=22, white=0.4),
    'charge_orb': dict(kind='mesh', shape='glow', path='inward', r=0.3, life=20, white=0.5),
    'beam':      dict(kind='mesh', shape='streak', path='travel', r=0.09, life=14, white=0.5, tail=0.6),
    'needle':    dict(kind='mesh', shape='streak', path='travel', r=0.04, life=10, white=0.4, tail=0.3),
    'bolt':      dict(kind='mesh', shape='streak', path='fall', r=0.06, life=8, white=0.7, tail=1.0),
    'ring':      dict(kind='mesh', shape='ring', path='at_target', r=0.3, life=16, white=0.2, grow=[0.3, 1.7]),
    'ring_in':   dict(kind='mesh', shape='ring', path='at_target', r=0.5, life=16, white=0.2, grow=[1.7, 0.3]),
    'ring_user': dict(kind='mesh', shape='ring', path='at_user', r=0.35, life=18, white=0.2, grow=[0.4, 1.6]),
    'wave_ring': dict(kind='mesh', shape='ring', path='travel', r=0.28, life=18, white=0.2, grow=[0.6, 1.4]),
    'slash':     dict(kind='mesh', shape='slash', path='at_target', r=0.5, life=10, white=0.5),
    'claw':      dict(kind='mesh', shape='slash', path='at_target', r=0.42, life=10, white=0.4, count=3),
    'fist':      dict(kind='mesh', shape='sphere', path='travel', r=0.16, life=10, white=0.3),
    'foot':      dict(kind='mesh', shape='cone', path='travel', r=0.2, life=10, white=0.3),
    'fang':      dict(kind='mesh', shape='cone', path='at_target', r=0.12, life=12, white=0.5, count=2),
    'horn':      dict(kind='mesh', shape='cone', path='travel', r=0.1, life=12, white=0.4),
    'wall':      dict(kind='mesh', shape='cylinder', path='at_user', r=0.55, life=24, white=0.1, pulse=True),
    'glow':      dict(kind='mesh', shape='glow', path='at_target', r=0.3, life=14, white=0.4, pulse=True),
    'glow_user': dict(kind='mesh', shape='glow', path='at_user', r=0.3, life=16, white=0.4, pulse=True),
    # The whole screen, not a battler (FLASH's AnimTask_Flash, HAZE's scrolling fog): halfway between the two, the middle of the frame.
    'glow_mid':  dict(kind='mesh', shape='glow', path='mid', r=0.8, life=16, white=0.6, pulse=True),
    'splat':     dict(kind='mesh', shape='ring', path='at_target', r=0.25, life=8, white=0.6, grow=[0.2, 1.4]),
    'star':      dict(kind='mesh', shape='glow', path='orbit', r=0.1, life=14, white=0.7, count=3),
    'eye':       dict(kind='mesh', shape='glow', path='at_user', r=0.12, life=20, white=0.7, pulse=True),
    # pictures FireRed draws that no earlier row stood for (they used to fall to `glow`, the stand-in, and the moves that draw only these
    # were counted as plain hits): a paw print, a cross (the X sign), a pointing finger, a copy of the battler (an after-image on the
    # user, a shade on the target), falling rain and falling hail.
    'paw':       dict(kind='mesh', shape='sphere', path='at_target', r=0.1, life=10, white=0.3, count=4),
    'cross':     dict(kind='mesh', shape='slash', path='at_target', r=0.4, life=18, white=0.5, count=2),
    'finger':    dict(kind='mesh', shape='cone', path='at_user', r=0.14, life=20, white=0.3, pulse=True),
    'afterimage': dict(kind='mesh', shape='glow', path='at_user', r=0.28, life=24, white=0.2, count=4),
    'shade':     dict(kind='mesh', shape='glow', path='at_target', r=0.35, life=20, white=0.1, count=2, pulse=True),
    # emitters (a kit picture)
    'flame':     dict(kind='emitter', picture='puff', path='travel', size=[0.1, 0.2], life=0.3, speed=0.4, spread=14, gravity=-0.6, count=3),
    'flame_burst': dict(kind='emitter', picture='puff', path='scatter', size=[0.12, 0.05], life=0.35, speed=1.4, spread=170, gravity=-0.9, count=4),
    'embers':    dict(kind='emitter', picture='spark', path='scatter', size=[0.06, 0.02], life=0.4, speed=1.0, spread=180, gravity=-0.4, count=3),
    'drops':     dict(kind='emitter', picture='drop', path='travel', size=[0.07, 0.04], life=0.35, speed=1.2, spread=24, gravity=1.6, count=3),
    'splash':    dict(kind='emitter', picture='drop', path='scatter', size=[0.08, 0.03], life=0.4, speed=1.4, spread=170, gravity=2.0, count=4),
    'leaves':    dict(kind='emitter', picture='leaf', path='scatter', size=[0.1, 0.08], life=0.5, speed=0.9, spread=180, gravity=0.5, count=3),
    'leaf_cut':  dict(kind='emitter', picture='leaf', path='travel', size=[0.1, 0.09], life=0.4, speed=0.8, spread=10, gravity=0.0, count=2),
    'shards':    dict(kind='emitter', picture='shard', path='scatter', size=[0.1, 0.05], life=0.45, speed=1.5, spread=180, gravity=2.2, count=4),
    'rocks':     dict(kind='emitter', picture='shard', path='fall', size=[0.14, 0.12], life=0.5, speed=0.6, spread=20, gravity=2.6, count=2),
    'smoke':     dict(kind='emitter', picture='puff', path='at_target', size=[0.12, 0.3], life=0.6, speed=0.3, spread=60, gravity=-0.5, count=4, blend='alpha'),
    'smoke_mid': dict(kind='emitter', picture='puff', path='mid', size=[0.12, 0.3], life=0.6, speed=0.3, spread=60, gravity=-0.5, count=4, blend='alpha'),
    'dust':      dict(kind='emitter', picture='puff', path='at_target', size=[0.1, 0.28], life=0.5, speed=0.5, spread=120, gravity=0.2, count=4, blend='alpha'),
    'sparkles':  dict(kind='emitter', picture='spark', path='at_target', size=[0.07, 0.03], life=0.6, speed=0.4, spread=180, gravity=-0.2, count=3),
    'sparkles_mid': dict(kind='emitter', picture='spark', path='mid', size=[0.07, 0.03], life=0.6, speed=0.4, spread=180, gravity=-0.2, count=3),
    'notes':     dict(kind='emitter', picture='ring', path='travel', size=[0.06, 0.1], life=0.6, speed=0.5, spread=30, gravity=-0.3, count=2),
    'hearts':    dict(kind='emitter', picture='spark', path='rise', size=[0.1, 0.07], life=0.7, speed=0.5, spread=40, gravity=-0.5, count=2),
    'bubbles':   dict(kind='emitter', picture='ring', path='rise', size=[0.06, 0.1], life=0.7, speed=0.4, spread=50, gravity=-0.4, count=3),
    'feathers':  dict(kind='emitter', picture='streak', path='scatter', size=[0.1, 0.07], life=0.7, speed=0.7, spread=180, gravity=0.7, count=2),
    'letters':   dict(kind='emitter', picture='ring', path='rise', size=[0.06, 0.12], life=0.8, speed=0.3, spread=20, gravity=-0.3, count=1),
    'thread':    dict(kind='emitter', picture='streak', path='travel', size=[0.04, 0.03], life=0.4, speed=1.0, spread=6, gravity=0.0, count=3, trail=True),
    'coins':     dict(kind='emitter', picture='spark', path='fall', size=[0.08, 0.08], life=0.6, speed=0.5, spread=40, gravity=1.8, count=2),
    'spores':    dict(kind='emitter', picture='soft', path='at_target', size=[0.06, 0.05], life=0.7, speed=0.3, spread=180, gravity=0.3, count=4),
    'gas':       dict(kind='emitter', picture='puff', path='travel', size=[0.1, 0.3], life=0.6, speed=0.5, spread=30, gravity=-0.1, count=3, blend='alpha'),
    'mist':      dict(kind='emitter', picture='soft', path='at_target', size=[0.15, 0.35], life=0.8, speed=0.2, spread=180, gravity=0.0, count=3, blend='alpha'),
    'mist_mid':  dict(kind='emitter', picture='soft', path='mid', size=[0.15, 0.35], life=0.8, speed=0.2, spread=180, gravity=0.0, count=3, blend='alpha'),
    'whirl':     dict(kind='emitter', picture='streak', path='orbit', size=[0.08, 0.04], life=0.6, speed=0.8, spread=180, gravity=0.0, count=3, trail=True),
    'fall_stuff': dict(kind='emitter', picture='soft', path='fall', size=[0.08, 0.06], life=0.5, speed=0.6, spread=40, gravity=1.5, count=3),
    'rain':      dict(kind='emitter', picture='drop', path='fall', size=[0.05, 0.04], life=0.5, speed=1.0, spread=10, gravity=2.2, count=4),
    'hail':      dict(kind='emitter', picture='shard', path='fall', size=[0.08, 0.06], life=0.5, speed=0.9, spread=14, gravity=2.0, count=3),
    'tint':      dict(kind='emitter', picture='soft', path='at_target', size=[0.2, 0.3], life=0.5, speed=0.1, spread=180, gravity=0.0, count=2),
    # not parts
    'stage':     dict(kind='stage'),
    'body':      dict(kind='body'),
}

# First match wins. A name is matched without its "gSpriteTemplate" or "SpriteTemplate" decoration, case as written.
RULES = [
    (r'PaletteBlend|ShakeMonOrTerrain', 'stage'),
    # the pictures that used to fall to `glow` (every sprite template of a script now matches a rule: the build stops at one that does not)
    (r'AssistPawprint', 'paw'),
    (r'BatonPassPokeball', 'orb_arc'),
    (r'BlockX|RedX', 'cross'),
    (r'^Conversion2', 'ring_in'),
    (r'^Conversion', 'glow_user'),
    (r'EndureEnergy', 'charge_orb'),
    (r'FollowMeFinger|TauntFinger', 'finger'),
    (r'LockOn', 'ring_in'),
    (r'BentSpoon|BowMon', 'glow_user'),
    (r'CurseGhost|Devil', 'shade'),
    (r'PsychUpSpiral', 'ring_user'),
    # gSlidingKickSpriteTemplate draws the HANDS_AND_FEET sprite (battle_anim_fight.c:143-152) and gRapidSpinSpriteTemplate the RAPID_SPIN sprite
    # (battle_anim_effects_3.c:412-421): each is a picture, not a task of the body, so each has its own form.
    (r'^SlidingKick', 'foot'),
    (r'^RapidSpin', 'whirl'),
    (r'^(SlideMon|HorizontalLunge|VerticalDip|FlyBallUp|FlyBallAttack|BounceBall|DiveBall)|SlideMonTo', 'body'),
    (r'HitSplat', 'splat'),
    (r'AirCutterSlice|AirWaveCrescent|KnockOffStrike', 'slash'),
    (r'SkyAttackBird', 'orb_big'),
    (r'PainSplitProjectile|TriAttackTriangle|SharpenSphere', 'orb_arc'),
    (r'LusterPurgeCircle|Recycle', 'ring'),
    (r'CurseNail', 'needle'),
    (r'Lick', 'fist'),
    (r'Explosion', 'flame_burst'),
    (r'FireBlastRing|FireSpiral|FireSpin|WillOWispFire', 'whirl'),
    (r'FireBlastCross|FireSpread', 'flame_burst'),
    (r'LargeFlame|OverheatFlame|OutrageFlame|DragonBreathFire|DragonRageFire|FlamethrowerFlame|FirePlume|EmberFlare|Ember\b|^Ember|SuperpowerFireball|WeatherBallFireDown', 'flame'),
    (r'Lightning|ThunderWave|Electricity|ElectricPuff|ZapCannonSpark', 'bolt'),
    (r'ThunderboltOrb|ZapCannonBall|KinesisZapEnergy|SparkElectricity', 'bolt'),
    (r'HydroCannonBeam|AuroraBeamRing|IceBeam|SignalBeam|HyperBeamOrb|Beam', 'beam'),
    (r'SolarBeamBigOrb|GrowingChargeOrb|GrowingShockWaveOrb|HydroCannonCharge|TailGlowOrb|AbsorptionOrb|StockpileAbsorption|PowerAbsorption', 'charge_orb'),
    (r'Orb', 'orb_homing'),
    (r'WaterPulseRing', 'ring'),
    (r'WaterPulseBubble', 'bubbles'),
    (r'WaterGunProjectile|WaterBubbleProjectile|WaterGunDroplet|SprayWaterDroplet|TearDrop|WaterHitSplat|WaterPulse|DiveWaterSplash', 'drops'),
    (r'WaterBubble|ToxicBubble|PoisonBubble|SmallBubblePair|SmallDriftingBubbles|AcidPoison|Bubble', 'bubbles'),
    (r'Whirlpool|MovementWaves|ThinRing|BlendThinRing|Supersonic|Screech|Uproar|HyperVoice|PsywaveRing|Ring', 'ring'),
    (r'Leaf|Petal|Flower|VineWhip|FrenzyPlant|Root|Seed|BulletSeed|SweetScent', 'leaves'),
    (r'SleepPowder|StunSpore|PoisonPowder|SporeParticle|Powder', 'spores'),
    (r'RockBlast|RockTomb|FallingRock|EruptionFalling|AncientPowerRock|SuperpowerRock|RockScatter|RockFragment|TwisterRock|IceBallChunk|IceGroundSpike|Icicle|Shard', 'rocks'),
    (r'Crystal|Snowball|PowderSnow|IceBall|Ice', 'shards'),
    (r'Dirt|Mud|Sand|Mound|Plume', 'dust'),
    (r'Smoke|SmogCloud|MistCloud|PoisonGasCloud|YawnCloud|Cloud|Gas|BreathPuff|Sludge', 'smoke'),
    (r'Mist|Fog', 'mist'),
    (r'Heart', 'hearts'),
    (r'MusicNote|Bell|Metronome|MetalSound|SonicBoom|WavyMusic|Whirlwind|RoarNoise|GustToTarget|EllipticalGust|AirWave|AirCutter|RazorWind|Tornado', 'notes'),
    (r'Letter|Snore|Z\b|Zzz', 'letters'),
    (r'Feather|Angel', 'feathers'),
    (r'Coin|Present|Coin', 'coins'),
    (r'WebThread|SpiderWeb|StringWrap|ConstrictBinding|Thread|String', 'thread'),
    (r'Needle|Spike|Pin|Stinger|Fury', 'needle'),
    (r'Fang|SharpTeeth|ViceGrip|ClampJaw|Guillotine|SuperFang|Teeth', 'fang'),
    (r'Horn|Megahorn', 'horn'),
    (r'Scratch|Claw|Slash|Slice|Cutting|Cutter|Swords|Blade|FalseSwipe|Swipe|Cut', 'slash'),
    (r'Foot|Stomp|Kick', 'foot'),
    (r'Fist|Punch|Hand|Clap|Chop|Thrust|Bonemerang|SpinningBone|Slam|ArmThrust|Pencil', 'fist'),
    (r'Wall|Barrier|Protect|Guard|Reflect|LightScreen|MagicCoat|MirrorCoat', 'wall'),
    (r'Star|Sparkle|Sparkling|Confetti|Halo|Wish|Granting|Spotlight|Sunlight|Moonlight|Moon|Sun', 'sparkles'),
    (r'Eye|Leer|Opening|Magnify|Alert|Question|Exclamation|Anger|Mark|Kinesis', 'eye'),
    (r'Egg|Ball|Bomb|Boulder|Pellet|Bag|Bottle|Throw|Coin', 'orb_arc'),
    (r'Fire|Flame|Burn', 'flame'),
    (r'Spark|Electric|Zap', 'embers'),
    (r'Water|Rain|Drop', 'drops'),
    (r'Impact|Cross|Blast|Burst|Scatter|Random', 'flame_burst'),
]
DEFAULT = 'glow'      # the stand-in: no template of a script may fall to it (build() stops at one that does)

# Modifiers a name carries: they change the form's numbers (multiplier of the radius or size, of the life, a path word).
MODIFIERS = [
    (r'Small', dict(scale=0.7)), (r'Big|Large', dict(scale=1.4)), (r'Medium', dict(scale=1.0)), (r'Fast', dict(life=0.7)),
    (r'Slow', dict(life=1.4)), (r'Falling|Down', dict(path='fall')), (r'Rising|Up\b|Up$', dict(path='rise')),
    (r'Spiral|Spin|Orbit|Swirling', dict(path='orbit')), (r'Inward|Shrinking|Absorb', dict(path='inward')),
    (r'Outward|Expanding|Opening', dict(path='scatter')), (r'Homing|Seek|LockOn', dict(path='homing')),
    (r'Projectile|ToTarget|Lunge|Flying|Fly\b', dict(path='arc')),
]


def clean(template):
    t = template
    t = re.sub(r'^g', '', t)
    t = re.sub(r'SpriteTemplate$', '', t)
    t = re.sub(r'^SpriteTemplate_', '', t)
    return t


def form_of(name):
    for pattern, form in RULES:
        if re.search(pattern, name):
            return form, pattern
    return DEFAULT, None


def row_of(template):
    """A sprite named `template/anim` (tools/move_facts.py: its callback draws the anim an argument picks) takes the form of that
    picture when a rule names it (gFistFootSpriteTemplate/sAnim_Fist is a fist, /sAnim_FootWide a foot), else its template's; the
    size, life and path are its template's."""
    template, _, anim = template.partition('/')
    name = clean(template)
    form, why = form_of(re.sub(r'^s(Anim_)?', '', anim)) if anim else (DEFAULT, None)
    if why is None:
        form, why = form_of(name)
    spec = dict(FORMS[form])
    row = {'form': form}
    if spec['kind'] in ('stage', 'body'):
        row['kind'] = spec['kind']
        return row
    scale, life = 1.0, 1.0
    for pattern, mod in MODIFIERS:
        if re.search(pattern, name):
            scale *= mod.get('scale', 1.0)
            life *= mod.get('life', 1.0)
            if 'path' in mod:
                spec['path'] = mod['path']
    for key, value in spec.items():
        if key == 'r':
            value = round(value * scale, 4)
        elif key == 'life' and spec['kind'] == 'mesh':
            value = max(4, round(value * life))
        elif key == 'life':
            value = round(value * life, 3)
        elif key == 'size':
            value = [round(value[0] * scale, 4), round(value[1] * scale, 4)]
        row[key] = value
    return row


# What a sprite graphics tag a script loads (`loadspritegfx ANIM_TAG_*`) stands for in our kit: the form a move whose script draws only
# the plain hit splat takes from the graphics it loads (#698: FireRed's own script decides, not a hand table). These are graphics that a
# visual TASK draws (no sprite template of its own to take a form from): HANDS_AND_FEET (the tasks of MACH PUNCH and the kicks), ROCKS and
# MUD_SAND (ROLLOUT's task), SWEAT_DROP (FACADE's and ENDEAVOR's tasks), RAPID_SPIN.
TAG_FORMS = {
    'ANIM_TAG_HANDS_AND_FEET': 'foot', 'ANIM_TAG_RAPID_SPIN': 'whirl', 'ANIM_TAG_ROCKS': 'rocks', 'ANIM_TAG_MUD_SAND': 'dust',
    'ANIM_TAG_SWEAT_DROP': 'drops',
    # drawn by the tasks of RAIN DANCE and HAIL (CreateRaindrops, Hail), WATER SPORT (WaterSport), BARRAGE (BarrageBall), DESTINY BOND
    # (DestinyBondWhiteShadow), GRUDGE (GrudgeFlames) and SKILL SWAP (SkillSwap)
    'ANIM_TAG_RAIN_DROPS': 'rain', 'ANIM_TAG_HAIL': 'hail', 'ANIM_TAG_ICE_CRYSTALS': 'shards', 'ANIM_TAG_GLOWY_BLUE_ORB': 'bubbles',
    'ANIM_TAG_RED_BALL': 'orb_arc', 'ANIM_TAG_WHITE_SHADOW': 'shade', 'ANIM_TAG_PURPLE_FLAME': 'flame', 'ANIM_TAG_BLUEGREEN_ORB': 'orb_homing',
}
# The tasks that draw a copy of a battler, with no graphics tag of their own to take a form from (DOUBLE TEAM's after-images, ROLE PLAY's
# silhouette, NIGHTMARE's, NIGHT SHADE's and SPITE's shades): a plain move whose script runs one takes its form.
TASK_FORMS = {
    'AnimTask_DoubleTeam': 'afterimage', 'AnimTask_RolePlaySilhouette': 'afterimage', 'AnimTask_NightmareClone': 'shade',
    'AnimTask_NightShadeClone': 'shade', 'AnimTask_SpiteTargetShadow': 'shade',
}
# Every other tag a plain move can load, said out loud: it gives no form, and the move keeps what its script draws (its splat and its body
# steps). A tag in neither table stops the build (gen_move_o1.py), so a new one is a decision, never a silent skip.
#   IMPACT is the splat itself; ROUND_SHADOW is the attacker drawn as a ball by gFlyBallUp/AttackSpriteTemplate (battle_anim_flying.c:129-150)
#   and gBounceBallShrink/LandSpriteTemplate (battle_anim_flying.c:245-255, 267-277): body templates, steps of FLY and BOUNCE, not a part on the ground;
#   the rest are drawn by tasks and templates that have no form in our kit yet: the census counts those moves as generic.
NO_FORM_TAGS = [
    'ANIM_TAG_IMPACT', 'ANIM_TAG_ROUND_SHADOW',
    'ANIM_TAG_HORN_HIT', 'ANIM_TAG_HORN_HIT_2', 'ANIM_TAG_GHOSTLY_SPIRIT', 'ANIM_TAG_NAIL', 'ANIM_TAG_SPEED_DUST',
    'ANIM_TAG_ICE_CHUNK', 'ANIM_TAG_SPARKLE_6', 'ANIM_TAG_WATER_IMPACT', 'ANIM_TAG_ICE_CUBE',
]
# The same for the effect sprites Pokemon Showdown's battle animation names (tools/showdown_sprites.py): the parts of the moves FireRed
# has no script for.
SHOWDOWN_FORMS = {'rightchop': 'fist', 'fist': 'fist', 'foot': 'foot', 'wisp': 'glow', 'mudwisp': 'dust', 'heart': 'hearts', 'mistball': 'mist'}


# D-1164 (the moves kinds 152-386 learn, the ones Let's Go has no timeline for): three moves fell to the generic hit (a plain splat or the `glow`
# stand-in) because FireRed has no script for them (DEFOG, DOUBLE HIT: Showdown's animation of DOUBLE HIT is two plain wisps) or its script draws
# only the hit splat on a darkened background (PURSUIT: `fadetobg BG_DARK`, `monbg ANIM_TARGET`). Each takes forms of the kit that say what the move
# does: DOUBLE HIT two crossing slashes (the `cross` form counts two), DEFOG the wind and the mist it clears, PURSUIT the dark shade the target
# stands in and then the hit.
OWN_FORMS = {
    'MOVE_DOUBLE_HIT': ['cross', 'splat'],
    'MOVE_DEFOG': ['whirl', 'mist'],
    'MOVE_PURSUIT': ['shade', 'splat'],
    # D-1170 (the four the battle-looks smoke of the installed 1.0.0 candidate saw draw nothing): FireRed's scripts for them play screen tasks only
    # (a sway, a distortion, a metallic shine, a shake of the screen), and the smoke's stage showed no piece for them. Each takes forms that say
    # what it does: CURSE the dark shade on the foe and the eye that watches it, EXTRASENSORY a ring of pressure and stars, IRON DEFENSE the
    # glow and ring on the user, MAGNITUDE the dust and rocks the quake throws up.
    'MOVE_CURSE': ['shade', 'eye'],
    'MOVE_EXTRASENSORY': ['ring', 'star'],
    'MOVE_IRON_DEFENSE': ['glow_user', 'ring_user'],
    'MOVE_MAGNITUDE': ['dust', 'rocks'],
    # The seven that remained bare under MO-1 (the full 536-move battle-looks smoke of the 1.0.0 candidate 3 saw 'its look drew nothing'; none was in the
    # 315-move list, Let's Go has timelines for them): FireRed plays screen tasks only for them as for the four above.
    'MOVE_CONFUSION': ['glow_user', 'ring_in', 'sparkles'],      # the attacker's phase (it shakes and cycles to white), then the target's
    'MOVE_FAKE_OUT': ['glow', 'splat'],
    'MOVE_FLASH': ['glow_mid', 'sparkles_mid'],      # AnimTask_Flash lights the whole screen: no battler
    'MOVE_GROWTH': ['ring_user', 'leaves'],
    'MOVE_HARDEN': ['wall', 'glow_user'],
    'MOVE_HAZE': ['mist_mid', 'smoke_mid'],      # the fog scrolls over the whole screen and all battlers blend to black
    'MOVE_PSYCHIC': ['ring_in', 'eye'],
    # BUG-08145ec0 (generic-move-looks): the four that were left on the plain splat. FireRed's scripts for POUND, DOUBLE SLAP and MIRROR MOVE (it runs POUND's) draw only
    # the hit splat, and POWER TRIP (an added Gen 9 move, paired with PURSUIT's splat-only script) has none: each takes the form of the kit that says what the move does,
    # chosen by its type and category (Let's Go's and Brilliant Diamond's own hit effects for the moves are a fist, a palm, a copy and a dark surge).
    #   POUND (NORMAL, physical): the fist that lands, then the hit;  DOUBLE SLAP (NORMAL, physical, 2 to 5 hits): the open paw, then the hit;
    #   MIRROR MOVE (FLYING, status): the copy of the user (`afterimage`) and the ring it casts;  POWER TRIP (DARK, physical, stronger with the user's boosts): the glow of
    #   the boosts on the user, the dark shade the target stands in (PURSUIT's), then the hit.
    'MOVE_POUND': ['fist', 'splat'],
    'MOVE_DOUBLE_SLAP': ['paw', 'splat'],
    'MOVE_MIRROR_MOVE': ['afterimage', 'ring_user'],
    'MOVE_POWER_TRIP': ['glow_user', 'shade', 'splat'],
}


def added_of(path):
    """move-showdown.json -> {move: {'forms': [...]}}: the forms of the sprites of its Showdown animation, in the order they first appear."""
    if not Path(path).exists():
        raise SystemExit(f'{path} is missing: run tools/showdown_sprites.py first (the six added moves take their parts from it)')
    doc = json.loads(Path(path).read_text(encoding='utf-8'))
    out = {}
    for mid, m in doc['moves'].items():
        unmapped = [n for n in m['sprites'] if n not in SHOWDOWN_FORMS]
        if unmapped:
            raise SystemExit(f'{mid}: the Showdown sprites {unmapped} have no form in SHOWDOWN_FORMS: decide them in tools/build_move_parts.py')
        forms = list(dict.fromkeys(SHOWDOWN_FORMS[n] for n in m['sprites']))
        out[mid] = {'forms': forms}
    for mid, forms in OWN_FORMS.items():
        out[mid] = {'forms': list(forms)}
    return out


def build(template_names):
    for t in sorted(template_names):
        template, _, anim = t.partition('/')
        if form_of(clean(template))[1] is None and not (anim and form_of(re.sub(r'^s(Anim_)?', '', anim))[1]):
            raise SystemExit(f'{t}: no rule of RULES gives this picture a form (it would fall to the glow stand-in): add one in tools/build_move_parts.py')
    return {t: row_of(t) for t in sorted(template_names)}


def main(argv):
    args = [a for a in argv if not a.startswith('--')]
    decomp = Path(args[0]) if args else ROOT / 'reference' / 'pokefirered'
    out = Path(args[1]) if len(args) > 1 else ROOT / 'move-parts.json'
    moves = mf.facts(decomp)
    names = {t for m in moves.values() for t in m['all_templates']}
    table = build(names)
    doc = {
        'format': 1,
        'about': "Made by tools/build_move_parts.py; never edited by hand (MO-2). One row for each effect picture (sprite template) FireRed's "
                 "move scripts name: the form it stands for in our own 3D kit, a mesh shape or an emitter's picture, its path, size and life. "
                 "`stage` and `body` rows are tasks of the stage and of the user's body, not parts. Only the names of FireRed's scripts are used. `tags` says what each sprite graphics tag a script loads stands for, `added` the "
                 "forms of the moves FireRed has no script for, from Showdown's animation of them.",
        'forms': FORMS,
        'tags': TAG_FORMS,
        'task_forms': TASK_FORMS,
        'no_form_tags': NO_FORM_TAGS,
        'added': added_of(ROOT / 'move-showdown.json'),
        'templates': table,
    }
    out.write_text(json.dumps(doc, indent=1) + '\n', encoding='utf-8', newline='\n')
    from collections import Counter
    c = Counter(r['form'] for r in table.values())
    print(len(table), 'templates;', ', '.join(f'{k} {v}' for k, v in c.most_common()))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
