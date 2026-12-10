"""Each move's own screen tasks, read from FireRed's own animation scripts (design 0.11.0 "a look for every move", ML-7, ML-12,
ML-13, step L4's tool half).

Reads the decomposition's data/battle_anim_scripts.s (and include/constants, src/battle_anim*.c where a task's arguments
are read) and writes data/move-screen-tasks.json: for each of FireRed's 354 moves and each of its turns (a
`choosetwoturnanim` script has two, as tools/move_sounds.py splits them) the SCREEN TASKS in order, each as one of our own
named kinds with its frame (60 a second, from the start of the turn's animation), its arguments as FireRed's C code reads
them and its length where that code states it; the frame of the first target shake or hit sprite (ML-12); and for each of
the 182 moves FireRed lacks, the tasks of the FireRed move the sounds data already paired it with (data/move-sounds.json:
no second pairing is made here). The status conditions' own scripts (burn, poison, paralysis, sleep, freeze, confusion, and
the three other rows of the same table) are read the same way as their own rows.

The frames are counted exactly as tools/move_sounds.py counts them (this tool walks the script with that tool's own walker, so
a task and a sound of one script share one clock; the header of that tool says how a `delay` and a wait are counted).

The kinds (`kind`), and the FireRed tasks, commands and sprite templates each takes:
  mon_shake      the MODEL shakes (who: attacker, target, ...): AnimTask_ShakeMon (toggles to the offset and back), ShakeMon2
                 (mirrors the offset), ShakeMonInPlace, ShakeAndSinkMon, ShakeTargetBasedOnMovePowerOrDmg, ShakeTargetInPattern,
                 AnimTask_HorizontalShake on a battler or on all battlers.
  ground_shake   the stage shakes: AnimTask_HorizontalShake on the terrain, AnimTask_ShakeBattleTerrain, and
                 gShakeMonOrTerrainSpriteTemplate on the background (its mode 0 and 1).
  screen_shake   the same template in its modes 2 and 3 (every sprite's offset: the battlers and what is drawn over them).
  colour_wash    a tint of named palettes (the background, a battler, ...) from FireRed's 15-bit colour: AnimTask_BlendBattleAnimPal,
                 BlendBattleAnimPalExclude, BlendNonAttackerPalettes, BlendColorCycle, BlendMonInAndOut, SetGrayscaleOrOriginalPal,
                 gSimplePaletteBlendSpriteTemplate, gComplexPaletteBlendSpriteTemplate.
  screen_flash   AnimTask_Flash (FLASH: the battlers go black and the background white, then fade back), AnimTask_FadeScreenToWhite,
                 AnimTask_HardwarePaletteFade (the screen fades to or from a colour).
  screen_overlay a whole-screen layer or window (FAKE OUT's darkened strip, the spotlight, SCARY FACE, the fogs, SURF's wave).
  invert         AnimTask_InvertScreenColor (which of the background, the attacker, the target).
  background     fadetobg, fadetobgfromset, changebg, restorebg (the backdrop by its FireRed name) and the tasks that load or
                 move a backdrop of one move (SetPsychicBackground, ...).
  bg_slide       AnimTask_StartSlidingBg (the backdrop slides: speed per frame in 1/256 of a pixel, mirrored for a foe attacker).
  alpha_blend    setalpha (the translucent layer the move's battlers draw on) and blendoff.
  battler_hide, battler_show, battler_move
                 the battler made invisible or visible or moved by the move itself: the `invisible` and `visible` commands, the
                 tasks behind DIG, TELEPORT, MINIMIZE, SUBSTITUTE, the ones that fade the attacker, and the ball sprites that carry
                 FLY, BOUNCE and DIVE off the field and back.
Every task name the tool meets that it turns into none of these is COUNTED in `unread_tasks` with how many scripts use it, and
named: nothing is guessed and nothing is dropped. A task that only answers a question for the script (the queries of
move_sounds.py) and the sound tasks are not screen tasks and are left to that tool. FireRed's particle sprites (2D pictures)
are not drawn (the old ruling A-4) and are not counted; `commands_not_read` counts the script commands that make none of the
kinds (loading pictures, splitting layers) for the same reason.
"""
import argparse
import collections
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / 'letsgo'))
import game_data  # noqa: E402
import move_sounds as ms  # the same walker, the same decomposition reader, the same pairing

ROOT = pathlib.Path(__file__).resolve().parents[1]
FRAME_RATE = ms.FRAME_RATE

BATTLER = ['attacker', 'target', 'attacker_partner', 'target_partner', 'player_left', 'player_right', 'opponent_left',
           'opponent_right', 'attacker']
PALETTE_BITS = ['background', 'attacker', 'target', 'attacker_partner', 'target_partner', 'anim_bg_1', 'anim_bg_2']
BATTLER_PALETTE_BITS = ['player_left', 'player_right', 'opponent_left', 'opponent_right']
EXCLUDE_MODES = {0: 'all but the attacker', 1: 'all but the target', 2: 'all but the attacker and the background',
                 3: 'all but the target and the background', 4: 'all but the attacker and the target', 5: 'everything',
                 6: 'all but the background and the attacker\'s partner', 7: 'all but the background and the target\'s partner'}
MOVE_SHAKE_MODES = {0: 'ground x', 1: 'ground y', 2: 'screen x', 3: 'screen y'}

# What each name of FireRed's code becomes. A name not here is counted unread (never dropped).
SHAKE_TASKS = {'AnimTask_ShakeMon', 'AnimTask_ShakeMon2', 'AnimTask_ShakeMonInPlace', 'AnimTask_ShakeAndSinkMon',
               'AnimTask_ShakeTargetBasedOnMovePowerOrDmg', 'AnimTask_ShakeTargetInPattern', 'AnimTask_HorizontalShake',
               'AnimTask_ShakeBattleTerrain'}
WASH_TASKS = {'AnimTask_BlendBattleAnimPal', 'AnimTask_BlendBattleAnimPalExclude', 'AnimTask_BlendNonAttackerPalettes',
              'AnimTask_BlendColorCycle', 'AnimTask_BlendMonInAndOut', 'AnimTask_SetGrayscaleOrOriginalPal'}
FLASH_TASKS = {'AnimTask_Flash', 'AnimTask_FadeScreenToWhite', 'AnimTask_HardwarePaletteFade'}
BG_TASKS = {'AnimTask_SetPsychicBackground', 'AnimTask_LoadSandstormBackground', 'AnimTask_MoveSeismicTossBg',
            'AnimTask_SeismicTossBgAccelerateDownAtEnd', 'AnimTask_MoveSkyUppercutBg', 'AnimTask_PositionFissureBgOnBattler',
            'AnimTask_MementoHandleBg', 'AnimTask_HeartsBackground', 'AnimTask_CurseStretchingBlackBg'}
# The battler the C reads from the task's own argument 0 (anim bank: 0 attacker, 1 target, 2 and 3 the partners). Every other task
# of HIDE_TASKS has the attacker hard-coded in its C (gBattleAnimAttacker / GetAnimBattlerSpriteId(ANIM_ATTACKER)):
# AttackerFadeToInvisible, AttackerFadeFromInvisible, SetAttackerInvisibleWaitForSignal, SubstituteFadeToInvisible,
# MonToSubstitute, SwapMonSpriteToFromSubstitute, Teleport, Minimize, SkullBashPosition, SwitchOutShrinkMon, Withdraw, the
# Dig tasks, and the ball sprites of FLY, BOUNCE and DIVE. SetAllNonAttackersInvisiblity is every battler but the attacker.
HIDE_WHO_ARG = {'AnimTask_SlideOffScreen': 0}
HIDE_TASKS = {'AnimTask_AttackerFadeToInvisible': ('battler_hide', 'attacker_fades_out'),
              'AnimTask_SetAttackerInvisibleWaitForSignal': ('battler_hide', 'attacker_hidden_until_signal'),
              'AnimTask_SetAllNonAttackersInvisiblity': ('battler_hide', 'all_but_attacker'),
              'AnimTask_SubstituteFadeToInvisible': ('battler_hide', 'substitute_fades_out'),
              'AnimTask_AttackerFadeFromInvisible': ('battler_show', 'attacker_fades_in'),
              'AnimTask_MonToSubstitute': ('battler_move', 'mon_to_substitute'),
              'AnimTask_SwapMonSpriteToFromSubstitute': ('battler_move', 'swap_with_substitute'),
              'AnimTask_Teleport': ('battler_move', 'teleport'),
              'AnimTask_Minimize': ('battler_move', 'minimize'),
              'AnimTask_SlideOffScreen': ('battler_move', 'slide_off_screen'),   # WHO from argument 0 (ROAR, WHIRLWIND: the target)
              'AnimTask_SkullBashPosition': ('battler_move', 'skull_bash_position'),
              'AnimTask_SwitchOutShrinkMon': ('battler_move', 'switch_out_shrink'),
              'AnimTask_Withdraw': ('battler_move', 'withdraw')}
# The ball sprites that make the attacker invisible and give it back (battle_anim_flying.c): FLY, BOUNCE, DIVE.
BALL_TEMPLATES = {'gFlyBallUpSpriteTemplate': ('battler_hide', 'fly_up'),
                  'gFlyBallAttackSpriteTemplate': ('battler_show', 'fly_attack_ends'),
                  'gBounceBallShrinkSpriteTemplate': ('battler_hide', 'bounce_shrink'),
                  'gBounceBallLandSpriteTemplate': ('battler_show', 'bounce_land_ends'),
                  'gDiveBallSpriteTemplate': ('battler_hide', 'dive_ball')}


# The Pokemon's own movements are ours to keep (ML-15): the tasks whose C code scales, sways, turns, squashes or moves a BATTLER's
# sprite (not an effect sprite). name -> (how, who, argument names). `who` is the argument that holds the battler (0 attacker,
# 1 target as FireRed's anim bank) or the fixed battler the C code reads (GetAnimBattlerSpriteId(ANIM_ATTACKER)); the names come
# from the comment above the task in src/battle_anim_*.c, a name 'who' marks the battler's own argument.
BODY_TASKS = {
    'AnimTask_AttackerPunchWithTrace': ('punch_with_trace', 'attacker', ['trace_colour', 'trace_blend']),
    'AnimTask_MoveAttackerMementoShadow': ('memento_shadow_scanlines', 'attacker', []),
    'AnimTask_MoveTargetMementoShadow': ('memento_shadow_scanlines', 'target', []),
    'AnimTask_TranslateMonElliptical': ('ellipse', 0, ['who', 'width', 'height', 'loops', 'speed']),
    'AnimTask_TranslateMonEllipticalRespectSide': ('ellipse', 0, ['who', 'width', 'height', 'loops', 'speed']),
    'AnimTask_ScaleMonAndRestore': ('scale_and_restore', 3, ['x_scale_delta', 'y_scale_delta', 'duration', 'who', 'sprite_mode']),
    'AnimTask_SwayMon': ('sway', 4, ['axis', 'amplitude', 'period', 'count', 'who']),
    'AnimTask_RotateMonSpriteToSide': ('rotate_to_side', 2, ['angle_per_step', 'steps', 'who', 'mode']),
    'AnimTask_RotateMonToSideAndRestore': ('rotate_to_side_and_restore', 2, ['angle_per_step', 'steps', 'who', 'mode']),
    'AnimTask_RockMonBackAndForth': ('rock', 0, ['who', 'rocks', 'speed_increase']),
    'AnimTask_WindUpLunge': ('wind_up_lunge', 0, ['who', 'x_speed', 'wave_amplitude', 'first_duration', 'delay_before_lunge',
                                                  'lunge_x', 'lunge_duration']),
    'AnimTask_Splash': ('splash_hops', 0, ['who', 'hops']),
    'AnimTask_DeepInhale': ('deep_inhale', 0, ['who']),
    'AnimTask_SquishAndSweatDroplets': ('squish_vertical', 0, ['who', 'squishes']),
    'AnimTask_SmellingSaltsSquish': ('squish_horizontal', 0, ['who', 'squishes']),
    'AnimTask_SlackOffSquish': ('slack_off_squish', 0, ['who']),
    'AnimTask_AcidArmor': ('acid_armor_wave', 0, ['who']),
    'AnimTask_FlailMovement': ('flail', 0, ['who']),
    'AnimTask_PainSplitMovement': ('pain_split_deform', 0, ['who', 'transformation']),
    'AnimTask_UproarDistortion': ('uproar_wobble', 0, ['who']),
    'AnimTask_GrowAndShrink': ('grow_and_shrink', 'attacker', []),
    'AnimTask_AttackerStretchAndDisappear': ('stretch_and_disappear', 'attacker', []),
    'AnimTask_DefenseCurlDeformMon': ('defense_curl_deform', 'attacker', []),
    'AnimTask_EruptionLaunchRocks': ('eruption_squish', 'attacker', []),
    'AnimTask_ExtremeSpeedMonReappear': ('reappear_after_extreme_speed', 'attacker', []),
    'AnimTask_HelpingHandAttackerMovement': ('helping_hand_lunges', 'attacker', []),
    'AnimTask_MeditateStretchAttacker': ('meditate_stretch', 'attacker', []),
    'AnimTask_SpitUpDeformMon': ('spit_up_deform', 'attacker', []),
    'AnimTask_StockpileDeformMon': ('stockpile_deform', 'attacker', []),
    'AnimTask_SwallowDeformMon': ('swallow_deform', 'attacker', []),
    'AnimTask_StretchAttackerUp': ('stretch_up', 'attacker', []),
    'AnimTask_StrongFrustrationGrowAndShrink': ('strong_frustration_grow_and_shrink', 'attacker', []),
    'AnimTask_TeeterDanceMovement': ('teeter_sway', 'attacker', []),
    'AnimTask_ThrashMoveMonHorizontal': ('thrash_horizontal', 'attacker', []),
    'AnimTask_ThrashMoveMonVertical': ('thrash_vertical', 'attacker', []),
    'AnimTask_TormentAttacker': ('torment_squash', 'attacker', []),
    'AnimTask_VoltTackleAttackerReappear': ('volt_tackle_reappear', 'attacker', []),
    'AnimTask_WaterSpoutLaunch': ('water_spout_launch', 'attacker', []),
    'AnimTask_DragonDanceWaver': ('scanline_waver', 'attacker', []),
    'AnimTask_TransformMon': ('transform_into_target', 'attacker', ['mode']),
    'AnimTask_StretchTargetUp': ('stretch_up', 'target', []),
    'AnimTask_GrowAndGrayscale': ('grow_and_grayscale', 'target', []),
    'AnimTask_ExtremeSpeedImpact': ('extreme_speed_impact', 'target', []),
    'AnimTask_MoveHeatWaveTargets': ('heat_wave_pushes_targets', 'target', []),
    'AnimTask_ExtrasensoryDistortion': ('scanline_slices', 'target', ['stage']),
}
# Whole-screen layers and windows (not a battler's sprite or palette, not one effect sprite): `screen_overlay`, with what it is.
SCREEN_OVERLAYS = {
    'AnimTask_FakeOut': 'a window that darkens the screen around a bright strip (letterbox)',
    'AnimTask_CreateSpotlight': 'a window that darkens the screen except a spot',
    'AnimTask_RemoveSpotlight': 'the spotlight window is taken away',
    'AnimTask_ScaryFace': 'a full-screen face layer, blended over the stage',
    'AnimTask_HazeScrollingFog': 'a full-screen fog layer that scrolls, the battlers faded to black',
    'AnimTask_MistBallFog': 'a full-screen fog layer',
    'AnimTask_CreateSurfWave': 'a full-screen wave layer that sweeps over the stage',
    'AnimTask_DrawFallingWhiteLinesOnAttacker': 'white lines falling over the attacker through a window mask',
}
# The same for sprite templates that are only dummies carrying a callback that moves a battler (battle_anim_mon_movement.c).
BODY_TEMPLATES = {
    'gHorizontalLungeSpriteTemplate': ('lunge', 'attacker', ['frames_each_way', 'pixels_per_frame']),
    'gVerticalDipSpriteTemplate': ('dip', 2, ['frames_each_way', 'pixels_per_frame', 'who']),
    'gSlideMonToOriginalPosSpriteTemplate': ('slide_back_to_place', 0, ['who', 'axes', 'duration']),
    'gSlideMonToOffsetSpriteTemplate': ('slide_to_offset', 0, ['who', 'x', 'y', 'mirror_y_for_foe', 'duration']),
    'gSlideMonToOffsetAndBackSpriteTemplate': ('slide_to_offset_and_back', 0, ['who', 'x', 'y', 'mirror_y_for_foe', 'duration',
                                                                                'pause']),
}
# Why a task name is still unread, in one word: sprite (an effect sprite, a copy of the battler or pure drawing), palette (only
# colours of particles or of a copied palette buffer, no battler), sound, other. Filled by `UNREAD_WHY` below.
def _why(word, names):
    return {'AnimTask_' + n if n != 'GetIsDoomDesireHitTurn' else n: word for n in names.split()}


UNREAD_WHY = {
    # sprite: an effect sprite (bolts, orbs, drops, clouds, flames) or a COPY of a battler drawn as an effect (clones, shadows,
    # silhouettes, traces): the battler's own sprite and palette are not changed
    **_why('sprite', """StartSinAnimTimer TraceMonBlended ElectricBolt ElectricChargingParticles FrozenIceCube AirCutterProjectile
        BarrageBall CreateRaindrops CreateSmallSolarBeamOrbs DestinyBondWhiteShadow DoubleTeam DrillPeckHitSplats GlareEyeDots
        GrudgeFlames Hail ImprisonOrbs LeafBlade MorningSunLightBeam NightShadeClone NightmareClone OdorSleuthMovement
        RolePlaySilhouette Rollout ShockWaveLightning ShockWaveProgressingBolt ShrinkTargetCopy SketchDrawMon SkillSwap
        SmokescreenImpact SpeedDust SpiteTargetShadow StatusClearedEffect TransparentCloneGrowAndShrink VoltTackleBolt WaterSport
        WaterSpoutRain"""),
    # palette: only the colours of a particle's palette, or a palette buffer the script copies for a later restore
    **_why('palette', """AnimateGustTornadoPalette BlendParticle FlashAnimTagWithColor MusicNotesClearRainbowBlend MusicNotesRainbowBlend
        CycleMagicalLeafPal AllocBackupPalBuffer AlphaFadeIn BlendColorCycleByTag BlendPalInAndOutByTag Conversion2AlphaBlend
        ConversionAlphaBlend CopyPalFadedToUnfaded CopyPalUnfadedFromBackup CopyPalUnfadedToBackup FreeBackupPalBuffer
        FreeMusicNotesPals LoadMusicNotesPals RotateAuroraRingColors"""),
    # other: moves a battler's sprite between layers (no visible change by itself), or a query
    **_why('other', """InitMementoShadow SporeDoubleBattle GetIsDoomDesireHitTurn"""),
}


def split_args(text):
    """The arguments of a script line, split on the commas outside parentheses (RGB(31, 23, 0) is one argument)."""
    out, depth, cur = [], 0, ''
    for ch in text:
        if ch == '(':
            depth += 1
        elif ch == ')':
            depth -= 1
        if ch == ',' and depth == 0:
            out.append(cur.strip())
            cur = ''
        else:
            cur += ch
    if cur.strip():
        out.append(cur.strip())
    return out


class TaskScript(ms.Script):
    """The script of tools/move_sounds.py with its arguments split by parentheses (the sounds tool never reads the colours)."""

    def __init__(self, text):
        super().__init__(text)
        self.ops = [ms.Op(o.cmd, split_args(', '.join(o.args)), o.line) for o in self.ops]


class TaskEnv(ms.Env):
    """The sounds tool's constants, plus RGB(r, g, b), RGB_BLACK/RGB_WHITE and Q_8_8(x) (include/constants/rgb.h, gba/fixed)."""

    def value(self, token, depth=0):
        t = token.strip()
        m = re.fullmatch(r'RGB\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)', t)
        if m:
            r, g, b = map(int, m.groups())
            return r | (g << 5) | (b << 10)
        if re.fullmatch(r'RGB_\w+', t) and t in self.raw and self.raw[t].startswith('RGB('):
            return self.value(self.raw[t], depth + 1)
        if t == 'RGB_WHITEALPHA':          # (RGB_WHITE | RGB_ALPHA), rgb.h: the alpha bit 15 set
            return 0x7FFF | 0x8000
        m = re.fullmatch(r'Q_8_8\(\s*(-?[\d.]+)\s*\)', t)
        if m:
            return int(float(m.group(1)) * 256)
        return super().value(token, depth)


def load_defines(decomp):
    raw = ms.load_defines(decomp)
    rgb = pathlib.Path(decomp) / 'include/constants/rgb.h'
    for line in rgb.read_text(encoding='utf-8', errors='replace').splitlines():
        m = re.match(r'#define\s+(RGB_\w+)\s+(RGB\(\s*\d+\s*,\s*\d+\s*,\s*\d+\s*\))', line)
        if m:
            raw[m.group(1)] = m.group(2)
    return raw


def background_names(decomp):
    """BG_* number -> name, from include/constants/battle_anim.h."""
    out = {}
    text = (pathlib.Path(decomp) / 'include/constants/battle_anim.h').read_text(encoding='utf-8', errors='replace')
    for m in re.finditer(r'#define\s+(BG_[A-Z0-9_]+)\s+(\d+)\b', text):
        out.setdefault(int(m.group(2)), m.group(1))
    return out


def rgb15(v):
    """FireRed's 15-bit colour (5 bits each, red lowest) as the three 5-bit parts and as 8-bit RGB."""
    r, g, b = v & 31, (v >> 5) & 31, (v >> 10) & 31
    return {'rgb15': v, 'rgb': [round(r * 255 / 31), round(g * 255 / 31), round(b * 255 / 31)]}


def palettes(mask, with_battlers=False):
    names = [n for i, n in enumerate(PALETTE_BITS) if (mask >> i) & 1]
    if with_battlers:
        names += [n for i, n in enumerate(BATTLER_PALETTE_BITS) if (mask >> (7 + i)) & 1]
    return names


class TaskWalk(ms.Walk):
    """One run of a script, as the sounds walker runs it, collecting the screen tasks as it goes."""
    bg_names = {}
    SONGS = {}

    def __init__(self, *a, **kw):
        super().__init__(*a, **kw)
        self.tasks = []
        self.unread = collections.Counter()      # task name -> times created in this run
        self.not_read_cmds = collections.Counter()
        self.pending_hit = None
        self.cur = None            # the shared walker's length of the task or sprite being read

    # -- recording
    def num(self, tok):
        v = self.env.value(tok) if tok is not None else None
        return v

    def add(self, kind, task, frames=None, frames_exact=False, **fields):
        """One task. Its length is the shared walker's (tools/move_sounds.py task_frames / sprite_frames: the C code's own
        reading of the script's arguments) when that gives one, else the estimate the caller passes, marked inexact."""
        t = {'frame': self.frame, 'exact': self.exact, 'kind': kind, 'task': task}
        t.update(fields)
        if self.cur is not None:
            t['frames'], t['frames_exact'] = int(self.cur), True
        elif frames is not None:
            t['frames'], t['frames_exact'] = int(frames), bool(frames_exact)
        self.tasks.append(t)
        return t

    def who(self, tok):
        v = self.num(tok)
        return BATTLER[v] if v is not None and 0 <= v < len(BATTLER) else f'unread({tok})'

    # -- the run, counting the commands that make no kind
    def run(self):
        ops = self.s.ops
        while True:
            self.steps += 1
            if self.steps > ms.MAX_STEPS or self.pc >= len(ops):
                raise ms.ScriptError(f'{self.label}: runs past the end or loops')
            self.op = op = ops[self.pc]
            self.pc += 1
            fn = getattr(self, 'c_' + op.cmd, None)
            if fn is None:
                self.not_read_cmds[op.cmd] += 1
                continue
            if fn(op.args) == 'end':
                break
        self.finish()
        return self

    # -- commands that are kinds
    def c_fadetobg(self, a):
        bg = self.num(a[0])
        self.add('background', 'fadetobg', action='fade_to', bg=self.bg_names.get(bg, f'BG_{bg}'), bg_id=bg,
                 frames=ms.FADE_FRAMES, frames_exact=False)
        ms.Walk._fade(self, a)

    def c_fadetobgfromset(self, a):
        # Cmd_fadetobgfromset: the player's set when the TARGET is on the player's side; the walk's foe target takes the first.
        bg = self.num(a[0])
        self.add('background', 'fadetobgfromset', action='fade_to', bg=self.bg_names.get(bg, f'BG_{bg}'), bg_id=bg,
                 from_set=[self.bg_names.get(self.num(x), x) for x in a[:3]], frames=ms.FADE_FRAMES, frames_exact=False)
        ms.Walk._fade(self, a)

    def c_changebg(self, a):
        bg = self.num(a[0])
        self.add('background', 'changebg', action='change_to', bg=self.bg_names.get(bg, f'BG_{bg}'), bg_id=bg)

    def c_restorebg(self, a):
        self.add('background', 'restorebg', action='restore', frames=ms.FADE_FRAMES, frames_exact=False)
        ms.Walk._fade(self, a)

    def c_setalpha(self, a):
        self.add('alpha_blend', 'setalpha', on=True, eva=self.num(a[0]), evb=self.num(a[1]))

    def c_blendoff(self, a):
        self.add('alpha_blend', 'blendoff', on=False)

    def c_invisible(self, a):
        self.add('battler_hide', 'invisible', how='command', who=self.who(a[0]))

    def c_visible(self, a):
        self.add('battler_show', 'visible', how='command', who=self.who(a[0]))

    # -- sprite templates that are kinds
    def c_createsprite(self, a):
        tpl = a[0]
        args = a[3:]
        self.cur = ms.sprite_frames(tpl, self.numbers(args))
        if tpl in BODY_TEMPLATES:
            how, who, names = BODY_TEMPLATES[tpl]
            self.add_body(tpl, how, who, names, args)
        if tpl == 'gSimplePaletteBlendSpriteTemplate' and len(args) >= 5:
            mask, d, s, e, col = (self.num(x) for x in args[:5])
            self.add('colour_wash', tpl, palettes=palettes(mask), delay=d, start=s, end=e, **rgb15(col))
        elif tpl == 'gComplexPaletteBlendSpriteTemplate' and len(args) >= 7:
            mask, d, n, c1, w1, c2, w2 = (self.num(x) for x in args[:7])
            # AnimComplexPaletteBlend: blend the colour of arg 3 at weight arg 4, then the other pair, every d + 1 frames, n times.
            self.add('colour_wash', tpl, palettes=palettes(mask), delay=d, flashes=n,
                     first=dict(weight=w1, **rgb15(c1)), second=dict(weight=w2, **rgb15(c2)), steps='weight 16ths')
        elif tpl == 'gShakeMonOrTerrainSpriteTemplate' and len(args) >= 3:
            amount, gap, length, mode = (self.num(x) for x in args[:4])
            kind = 'ground_shake' if mode in (0, 1) else 'screen_shake'
            self.add(kind, tpl, amount=amount, delay=gap, axis='x' if mode in (0, 2) else 'y',
                     what=MOVE_SHAKE_MODES.get(mode, f'mode {mode}'))
        elif tpl in BALL_TEMPLATES:
            kind, how = BALL_TEMPLATES[tpl]
            # The ball sprite's own length depends on the battler's place on the screen (it ends off screen or when it has landed):
            # an estimate, SPRITE_FRAMES, never read.
            self.add(kind, tpl, how=how, who='attacker', frames=ms.SPRITE_FRAMES,
                     **({'when': 'when the ball sprite ends'} if kind == 'battler_show' else {}))
        self.cur = None
        super().c_createsprite(a)

    def add_body(self, task, how, who, names, real):
        """A `body_move`: the Pokemon itself moves, scales, sways or turns. who: an argument index or a fixed battler."""
        vals = [self.num(x) for x in real]
        fields = {}
        for i, nm in enumerate(names):
            if i < len(vals) and nm != 'who':
                fields[nm] = vals[i]
        battler = who if isinstance(who, str) else self.who(real[who] if who < len(real) else '0')
        extra = {'mirrored_for_foe_attacker': True} if task.endswith('RespectSide') else {}
        self.add('body_move', task, how=how, who=battler, args=fields, **extra)

    # -- visual tasks that are kinds
    def c_createvisualtask(self, a):
        name, real = a[0], a[2:]
        args = list(real) + ['0'] * 8     # an argument a script leaves out reads as 0 here
        if (name in ms.QUERIES or name == 'AnimTask_GetRolloutCounter' or name.startswith('SoundTask_')):
            return super().c_createvisualtask(a)
        n = self.num
        self.cur = task_len = ms.task_frames(name, self.numbers(real))
        if name in BODY_TASKS:
            how, who, names = BODY_TASKS[name]
            self.add_body(name, how, who, names, real)
        elif name == 'AnimTask_RapinSpinMonElevation':
            # battle_anim_effects_3.c: argument 0 false = the attacker's elevation, else the target's (the battler bends as DRAGON
            # DANCE's waver does)
            self.add('body_move', name, how='elevation_bend', who='attacker' if not n(args[0]) else 'target', args={})
        elif name == 'AnimTask_MoonlightEndFade':
            self.add('colour_wash', name, palettes=['background', 'attacker', 'target', 'attacker_partner', 'target_partner'],
                     mode='moonlight_end_fade')
        elif name == 'AnimTask_InitAttackerFadeFromInvisible':
            self.add('battler_show', name, how='attacker_fade_in_prepared', who='attacker')
        elif name in SCREEN_OVERLAYS:
            self.add('screen_overlay', name, what=SCREEN_OVERLAYS[name], args=[n(x) for x in real])
        elif name == 'AnimTask_SetAllNonAttackersInvisiblity':
            self.add('battler_hide' if n(args[0]) else 'battler_show', name, how='all_but_attacker', who='all_but_attacker')
        elif name == 'AnimTask_MetallicShine':
            # AnimTask_MetallicShine (battle_anim_dark.c): the attacker's own palette turns metallic and shines (HARDEN, IRON DEFENSE).
            self.add('colour_wash', name, palettes=['attacker'], mode='metallic_shine', keep_palette=bool(n(args[0])),
                     custom_colour=bool(n(args[1])), **rgb15(n(args[2])))
        elif name in ('AnimTask_ShakeMon', 'AnimTask_ShakeMon2', 'AnimTask_ShakeMonInPlace'):
            who = self.who(args[0])
            x, y, count, d = n(args[1]), n(args[2]), max(n(args[3]), 1), n(args[4])
            mode = {'AnimTask_ShakeMon': 'to_offset_and_back', 'AnimTask_ShakeMon2': 'mirrored',
                    'AnimTask_ShakeMonInPlace': 'in_place'}[name]
            self.add('mon_shake', name, who=who, mode=mode, x=x, y=y, count=count, delay=d)
        elif name == 'AnimTask_ShakeAndSinkMon':
            who = self.who(args[0])
            self.add('mon_shake', name, who=who, mode='sink', x=n(args[1]), delay=n(args[2]),
                     sink_per_frame_256ths=n(args[3]))
        elif name == 'AnimTask_ShakeTargetBasedOnMovePowerOrDmg':
            self.add('mon_shake', name, frames=n(args[2]) * (n(args[1]) + 1), who='target',
                     mode='by_move_power' if n(args[0]) == 0 else 'by_damage', delay=n(args[1]), count=n(args[2]),
                     horizontal=bool(n(args[3])), vertical=bool(n(args[4])))
        elif name == 'AnimTask_ShakeTargetInPattern':
            self.add('mon_shake', name, frames=n(args[0]), who='target', mode='pattern', count=n(args[0]),
                     amplitude=n(args[1]), vertical=bool(n(args[2])), pattern=n(args[3]))
        elif name == 'AnimTask_HorizontalShake':
            what, intensity, length = n(args[0]), n(args[1]), n(args[2])
            max_battlers = self.env.value('MAX_BATTLERS_COUNT')
            offset = intensity + 3 if intensity else None      # 0: the move's power / 10 + 3, not known to a script
            fields = dict(x=offset, x_from='the argument + 3' if offset else 'the move power / 10 + 3', delay=1, count=length)
            if what == max_battlers + 1:
                self.add('ground_shake', name, what='terrain', axis='x', **fields)
            else:
                who = 'all_battlers' if what == max_battlers else self.who(args[0])
                self.add('mon_shake', name, who=who, mode='horizontal',
                         **fields)
        elif name == 'AnimTask_ShakeBattleTerrain':
            x, y, count, d = n(args[0]), n(args[1]), n(args[2]), n(args[3])
            self.add('ground_shake', name, what='terrain', axis='x and y', x=x, y=y, count=count, delay=d)
        elif name in ('AnimTask_BlendBattleAnimPal', 'AnimTask_BlendBattleAnimPalExclude'):
            d, s, e, col = n(args[1]), n(args[2]), n(args[3]), n(args[4])
            f = dict(delay=d, start=s, end=e, **rgb15(col))
            if name == 'AnimTask_BlendBattleAnimPal':
                f['palettes'] = palettes(n(args[0]), True)
            else:
                f['palettes'] = EXCLUDE_MODES.get(n(args[0]), f'mode {n(args[0])}')
            self.add('colour_wash', name, **f)
        elif name == 'AnimTask_BlendNonAttackerPalettes':
            d, s, e, col = n(args[0]), n(args[1]), n(args[2]), n(args[3])
            self.add('colour_wash', name, palettes='every battler but the attacker', delay=d,
                     start=s, end=e, **rgb15(col))
        elif name == 'AnimTask_BlendColorCycle':
            d, count, s, e, col = n(args[1]), n(args[2]), n(args[3]), n(args[4]), n(args[5])
            # Each blend is a palette fade from one weight to the other (BeginNormalPaletteFade): delay + 1 frames a step.
            self.add('colour_wash', name, palettes=palettes(n(args[0])), delay=d, blends=count, start=s, end=e, **rgb15(col))
        elif name == 'AnimTask_BlendColorCycleExclude':
            d, count, s, e, col = n(args[1]), n(args[2]), n(args[3]), n(args[4]), n(args[5])
            self.add('colour_wash', name, palettes='every battler but the attacker and the target', delay=d, blends=count,
                     start=s, end=e, **rgb15(col))
        elif name == 'AnimTask_BlendBackground':
            self.add('colour_wash', name, palettes=['anim_bg_1'], weight=n(args[0]), **rgb15(n(args[1])))
        elif name == 'AnimTask_FacadeColorBlend':
            self.add('colour_wash', name, frames=n(args[1]), palettes=[self.who(args[0])], mode='rotating colours',
                     duration=n(args[1]))
        elif name == 'AnimTask_SetCamouflageBlend':
            self.add('colour_wash', name, palettes=palettes(n(args[0])), delay=n(args[1]), start=n(args[2]), end=n(args[3]),
                     colour_from='the battle terrain (AnimTask_SetCamouflageBlend)')
        elif name == 'AnimTask_BlendMonInAndOut':
            who, col, top, d, times = self.who(args[0]), n(args[1]), n(args[2]), n(args[3]), n(args[4])
            self.add('colour_wash', name, frames=times * 2 * top * d, palettes=[who], delay=d, start=0,
                     end=top, blends=times, **rgb15(col))
        elif name == 'AnimTask_SetGrayscaleOrOriginalPal':
            self.add('colour_wash', name, palettes=[self.who(args[0])], mode='original' if n(args[1]) else 'grayscale')
        elif name == 'AnimTask_InvertScreenColor':
            self.add('invert', name, background=bool(n(args[0]) & 0x100), attacker=bool(n(args[1]) & 0x100),
                     target=bool(n(args[2]) & 0x100))
        elif name == 'AnimTask_Flash':
            # AnimTask_Flash_Step: 7 ticks of black battlers on a white background, then 16 steps of 2 ticks back.
            self.add('screen_flash', name, frames=7 + 16 * 2 + 1, mode='battlers_black_background_white_then_fade_back')
        elif name == 'AnimTask_FadeScreenToWhite':
            self.add('screen_flash', name, mode='background_cycles_to_white')
        elif name == 'AnimTask_HardwarePaletteFade':
            self.add('screen_flash', name, mode='hardware_fade', blend_cnt=n(args[0]), delay=n(args[1]), start=n(args[2]),
                     end=n(args[3]), reset_blend=n(args[4]))
        elif name == 'AnimTask_StartSlidingBg':
            self.add('bg_slide', name, x_per_frame_256ths=n(args[0]), y_per_frame_256ths=n(args[1]),
                     mirrored_for_foe_attacker=bool(n(args[2])), ends_on_arg_7_equal=n(args[3]))
        elif name in BG_TASKS:
            self.add('background', name, action='task', args=[n(x) for x in real])
        elif name in ('AnimTask_DigDownMovement', 'AnimTask_DigUpMovement'):
            # AnimTask_DigDownMovement(FALSE): the model bobs into the ground; (TRUE): it disappears. DigUpMovement(FALSE): it
            # shows underground; (TRUE): it rises out of the hole (battle_anim_ground.c).
            second = bool(n(args[0]))
            kind, how = {('AnimTask_DigDownMovement', False): ('battler_move', 'dig_down_bounce'),
                         ('AnimTask_DigDownMovement', True): ('battler_hide', 'dig_down_disappear'),
                         ('AnimTask_DigUpMovement', False): ('battler_move', 'dig_up_shown_underground'),
                         ('AnimTask_DigUpMovement', True): ('battler_show', 'dig_up_rises_from_hole')}[(name, second)]
            self.add(kind, name, how=how, who='attacker')
        elif name in HIDE_TASKS:
            kind, how = HIDE_TASKS[name]
            who = self.who(args[HIDE_WHO_ARG[name]]) if name in HIDE_WHO_ARG else 'attacker'
            self.add(kind, name, how=how, who=who, args=[n(x) for x in real])
        else:
            self.unread[name] += 1
        self.cur = None
        return super().c_createvisualtask(a)

def describe(w):
    d = {'tasks': w.tasks, 'hit': ({'frame': w.hit['frame'], 'exact': w.hit['exact'], 'by': w.hit['what']} if w.hit else None),
         'length': {'frame': w.length, 'exact': w.length_exact}}
    return d


def walk_move(script, env, label):
    """All turns of one script and its variants on the runtime queries, as tools/move_sounds.py walks them.
    Returns (turns, unread task Counter of every turn (once per script), command Counter)."""
    probe = TaskWalk(script, env, TaskWalk.SONGS, label).run()
    turns, turn_by = ms.turn_plan(probe, lambda t: TaskWalk(script, env, TaskWalk.SONGS, label, turn=t))
    out, unread, cmds = [], collections.Counter(), collections.Counter()
    for t in turns:
        w = TaskWalk(script, env, TaskWalk.SONGS, label, turn=t or 0).run()
        unread.update(w.unread)
        cmds.update(w.not_read_cmds)
        entry = describe(w)
        if t is not None:
            entry = dict(turn=t, **entry)
        variants = {}
        for q, value, domain in w.queries:
            if q in ms.SIDE_QUERIES or len(domain) < 2:
                continue
            for other in domain:
                if other == value:
                    continue
                try:
                    v = TaskWalk(script, env, TaskWalk.SONGS, label, turn=t or 0, answers={q: other}).run()
                except ms.ScriptError:
                    continue
                if v.tasks != w.tasks:
                    variants[f'{q}={other}'] = describe(v)
                    unread.update(v.unread)
        if variants:
            entry['variants'] = variants
        out.append(entry)
    return out, unread, cmds, turn_by


# General_TurnTrap's five scripts and the row each is stored as (the director picks the row from the trapping move).
TURN_TRAPS = [('Status_BindWrap', 'B_ANIM_TURN_TRAP_BIND'), ('Status_FireSpin', 'B_ANIM_TURN_TRAP_FIRE_SPIN'),
              ('Status_Whirlpool', 'B_ANIM_TURN_TRAP_WHIRLPOOL'), ('Status_Clamp', 'B_ANIM_TURN_TRAP_CLAMP'),
              ('Status_SandTomb', 'B_ANIM_TURN_TRAP_SAND_TOMB')]


def status_labels(text):
    """The labels of gBattleAnims_StatusConditions in order, with the `B_ANIM_STATUS_*` name each row's comment gives."""
    rows, on = [], False
    for line in text.splitlines():
        if line.startswith('gBattleAnims_StatusConditions'):
            on = True
            continue
        if on:
            m = re.match(r'\s*\.4byte\s+(\w+)\s*@\s*(\w+)', line)
            if m:
                rows.append((m.group(1), m.group(2)))
            elif line.strip() and not line.strip().startswith('.align'):
                break
    return rows


def build(decomp, sounds_path, data_dir=None):
    decomp = pathlib.Path(decomp)
    battle_all = json.loads((pathlib.Path(data_dir or game_data.data_dir(ROOT)) / 'battle_all.json').read_text(encoding='utf-8'))
    text = (decomp / 'data/battle_anim_scripts.s').read_text(encoding='utf-8', errors='replace')
    script = TaskScript(text)
    env = TaskEnv(load_defines(decomp))
    TaskWalk.bg_names = background_names(decomp)
    TaskWalk.SONGS = ms.song_names(decomp)
    moves, unread_moves, cmd_moves, failures = {}, collections.defaultdict(set), collections.defaultdict(set), {}
    for label in script.moves:
        if label in ('Move_NONE', 'Move_COUNT') or not label.startswith('Move_'):
            continue
        mid = 'MOVE_' + label[5:]
        try:
            turns, unread, cmds, turn_by = walk_move(script, env, label)
        except ms.ScriptError as e:
            failures[mid] = str(e)
            continue
        # ML-12: a status move carries no hit (ms.hit_for: the one rule the sounds data uses too).
        for turn in turns:
            turn['hit'] = ms.hit_for(battle_all['moves'][mid]['power'], turn['hit'])
            for variant in turn.get('variants', {}).values():
                variant['hit'] = ms.hit_for(battle_all['moves'][mid]['power'], variant['hit'])
        moves[mid] = {'source': 'script', 'script': label, 'turns': turns}
        if turn_by:
            moves[mid]['turn_by'] = turn_by
        for n in unread:
            unread_moves[n].add(mid)
        for n in cmds:
            cmd_moves[n].add(mid)
    if failures:
        raise ms.ScriptError('scripts not read: ' + '; '.join(f'{k}: {v}' for k, v in sorted(failures.items())))
    # The added moves: the pairing the sounds data already wrote, read from it, never made again here.
    sounds = json.loads(pathlib.Path(sounds_path).read_text(encoding='utf-8'))['moves']
    for mid, e in sounds.items():
        if e['source'] == 'pairing':
            like = e['like']
            if like not in moves:
                raise ms.ScriptError(f'{mid} is paired with {like}, which the scripts do not give')
            moves[mid] = {'source': 'pairing', 'like': like, 'reason': e['reason'], 'turns': moves[like]['turns']}
    for mid in moves:
        if mid not in sounds:
            raise ms.ScriptError(f'{mid} is not in the sounds data (move-sounds.json is not the one this tool pairs by)')
    status = {}
    for label, anim in status_labels(text):
        turns, unread, cmds, _by = walk_move(script, env, label)
        for turn in turns:      # a status condition is not a move that damages: no hit
            turn['hit'] = ms.hit_for(0, turn['hit'])
            for variant in turn.get('variants', {}).values():
                variant['hit'] = ms.hit_for(0, variant['hit'])
        status[anim] = {'script': label, 'turns': turns}
        for n in unread:
            unread_moves[n].add(anim)
        for n in cmds:
            cmd_moves[n].add(anim)
    # B_ANIM_TURN_TRAP (General_TurnTrap): the trapped battler's own per-turn animation, one script by the trapping move
    # (AnimTask_GetTrappedMoveAnimId); in each, as in a status row, the script's attacker and target are the one trapped battler.
    for label, anim in TURN_TRAPS:
        turns, unread, cmds, _by = walk_move(script, env, label)
        for turn in turns:
            turn['hit'] = ms.hit_for(0, turn['hit'])
            for variant in turn.get('variants', {}).values():
                variant['hit'] = ms.hit_for(0, variant['hit'])
        status[anim] = {'script': label, 'turns': turns}
        for n in unread:
            unread_moves[n].add(anim)
        for n in cmds:
            cmd_moves[n].add(anim)
    missing = sorted(n for n in unread_moves if n not in UNREAD_WHY)
    if missing:
        raise ms.ScriptError(f'unread tasks with no reason given in UNREAD_WHY (sort them: a kind, or sprite/palette/other): {missing}')
    unread = {n: {'scripts': len(s), 'why': UNREAD_WHY[n]}
              for n, s in sorted(unread_moves.items(), key=lambda kv: (-len(kv[1]), kv[0]))}
    cmds = {n: len(s) for n, s in sorted(cmd_moves.items(), key=lambda kv: (-len(kv[1]), kv[0]))}
    return moves, status, unread, cmds


def kind_counts(moves):
    """Moves with at least one task of each kind: {'firered': of the 354 scripts, 'all': of the 536 moves}."""
    firered, every = collections.Counter(), collections.Counter()
    for e in moves.values():
        kinds = {t['kind'] for turn in e['turns'] for t in turn['tasks']}
        every.update(kinds)
        if e['source'] == 'script':
            firered.update(kinds)
    return {'firered': dict(sorted(firered.items())), 'all': dict(sorted(every.items()))}


def write(moves, status, unread, cmds, path):
    lines = ['{']
    about = ("FireRed's own screen tasks per move, read by tools/move_tasks.py from data/battle_anim_scripts.s with the walker "
             "of tools/move_sounds.py. frame: 60 a second from the start of the move's animation (turn); exact false = a best "
             "estimate; frames: the task's own length where FireRed's code states it (frames_exact false: an estimate); "
             "kind: our own name, task: FireRed's; a horizontal shake's x is the offset FireRed's task holds (a battler moves half of it, rounded up, and back); colours are FireRed's 15-bit value (rgb15) and 8-bit RGB (rgb); a move "
             "with two turns lists each turn; in a status row the script's attacker and target are the one afflicted battler (battle_gfx_sfx_util.c); an added move takes the tasks of the FireRed move data/move-sounds.json pairs it "
             "with. unread_tasks: every task name met that is turned into no kind, with how many scripts use it and why it stays (sprite, palette, other). Never edit: "
             "regenerate.")
    lines.append(f'"about": {json.dumps(about)},')
    lines.append('"source": "data/battle_anim_scripts.s, src/battle_anim*.c, include/constants/battle_anim.h and rgb.h of the pokefirered decompilation; pairing from data/move-sounds.json",')
    lines.append(f'"frame_rate": {FRAME_RATE},')
    lines.append(f'"kind_counts": {json.dumps(kind_counts(moves), separators=(",", ":"))},')
    lines.append(f'"unread_tasks": {json.dumps(unread, separators=(",", ":"))},')
    lines.append(f'"commands_not_read": {json.dumps(cmds, separators=(",", ":"))},')
    lines.append('"status": {')
    items = sorted(status.items())
    for i, (k, v) in enumerate(items):
        lines.append(f'{json.dumps(k)}: {json.dumps(v, separators=(",", ":"))}' + (',' if i + 1 < len(items) else ''))
    lines.append('},')
    lines.append('"moves": {')
    items = sorted(moves.items())
    for i, (k, v) in enumerate(items):
        lines.append(f'{json.dumps(k)}: {json.dumps(v, separators=(",", ":"))}' + (',' if i + 1 < len(items) else ''))
    lines.append('}}')
    pathlib.Path(path).write_bytes(('\n'.join(lines) + '\n').encode('utf-8'))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--decomp', default=str(ROOT / 'reference/pokefirered'))
    ap.add_argument('--sounds', default=str(ROOT / 'data/move-sounds.json'))
    ap.add_argument('--data', default=game_data.data_dir(ROOT), help='the folder with battle_all.json (the data steps: FR3D_GAME_DATA, else data/)')
    ap.add_argument('--out', default=str(ROOT / 'data/move-screen-tasks.json'))
    args = ap.parse_args()
    moves, status, unread, cmds = build(args.decomp, args.sounds, args.data)
    print(f'{len(moves)} moves ({sum(1 for e in moves.values() if e["source"] == "script")} FireRed scripts, '
          f'{sum(1 for e in moves.values() if e["source"] == "pairing")} paired), {len(status)} status rows')
    print('moves with a task of each kind:', kind_counts(moves))
    why = collections.Counter(v['why'] for v in unread.values())
    print(f'unread task names: {len(unread)}', dict(why), '(scripts using each in the file)')
    write(moves, status, unread, cmds, args.out)
    print('wrote', args.out)


if __name__ == '__main__':
    main()
