"""Each move's own sounds, read from FireRed's own animation scripts (design 0.11.0 "a look for every move", ML-6).

Reads the decomposition's data/battle_anim_scripts.s (and include/constants, src/battle_anim_sound_tasks.c, sound/song_table.inc)
and writes data/move-sounds.json: for each of FireRed's 354 moves its sound cues in order (sound name and number, frame at
60 a second, pan), the frame of FireRed's first target shake or hit sprite (ML-12) and the script's length; and for each of
the 182 moves FireRed lacks, the cues of the FireRed move nearest to it by a written rule (`pair_added`).

How the frames are counted (every line below is FireRed's own code, src/battle_anim.c):
  * The script runs from the battle controller once a frame (BattleMainCB1); tasks run after it (BattleMainCB2, RunTasks).
  * `delay n` (Cmd_delay + WaitAnimFrameCount): n is counted down one a frame from the NEXT frame, the frame after it only
    arms the script, the frame after that runs the next command: the next command is n + 2 frames later (DELAY_FRAMES).
  * `playsewithpan`, `playse`: the frame the command runs. `waitplaysewithpan se, pan, w`: w frames later (Task_WaitAndPlaySE).
  * `loopsewithpan se, pan, w, n` (Task_LoopAndPlaySE): the first play at once, then one every w frames, n plays in all.
  * `panse se, from, to, step, d` (Task_PanFromInitialToTarget): plays at once at `from`, the pan then slides by `step` every
    d + 1 frames until it reaches `to`.
  * `createsoundtask` and `createvisualtask SoundTask_*`: the C task is simulated as its code runs (sound_task_* below).
  * `waitforvisualfinish`, `waitbgfade*`, `waitsound`, `end`: the script waits for tasks and sprites whose own length is in
    their C code. The length is read where a task's code states it by its arguments (ShakeMon, ShakeMon2, BlendBattleAnimPal,
    the background fades, the palette blends, the mon shakes and slides: `task_frames` and `sprite_frames` below, each from
    the C code that derives the length from the script's own arguments); every other sprite or task is counted SPRITE_FRAMES /
    TASK_FRAMES, the median of the largest small number among the arguments of FireRed's 1,910 sprites that have one. A cue
    after such a wait carries `exact: false`: its frame is the best estimate, never a measurement. A wait is exact only when
    EVERY item outstanding at it has a length read here; one estimated item makes the frames after it estimates.
    A length is the number of frames from the one the script created the item to the one the script's wait sees it gone:
    the callback or task calls are counted through to the call that destroys it (DestroyAnimSprite or DestroyAnimVisualTask,
    which lowers the count), plus one, because the script runs BEFORE the sprites and the tasks in a frame (BattleMainCB1,
    then BattleMainCB2: AnimateSprites, UpdatePaletteFade, RunTasks). Each hop SetCallbackToStoredInData6 makes costs one
    call: it only sets the next callback, which runs one frame later. `loadspritegfx` costs what `delay 1` does (Cmd_loadspritegfx
    sets sAnimFramesToWait = 1 and WaitAnimFrameCount): 3 frames. No other command of battle_anim.c's table waits: the list
    is in the pull request (only delay and loadspritegfx set sAnimFramesToWait to a count and the callback to
    WaitAnimFrameCount; waitforvisualfinish, waitbgfade*, waitsound and end wait by re-running themselves).
Pan: the raw numbers of the script (-64 the attacker's side, 63 the target's); FireRed's BattleAnimAdjustPanning mirrors them
when the foe is the attacker (the game applies that at play time, as the engine does).
A branch on a runtime value (the move's power, a friendship level, the weather, the terrain) takes the first value of the
query's domain (QUERIES); the other values are written as `variants` where their cues differ.
"""
import argparse, ast, collections, json, os, pathlib, re, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'letsgo'))
import game_data  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[1]
FRAME_RATE = 60
DELAY_FRAMES = 2          # a `delay n` costs n + DELAY_FRAMES frames (see the header)
SPRITE_FRAMES = 20        # a sprite's own length when its template is not read (median of the largest small argument)
TASK_FRAMES = 20          # a visual task's own length when its code is not read
FADE_FRAMES = 17          # a background fade: BeginHardwarePaletteFade(.., 16 steps, delay 0) plus the state step
CRY_FRAMES = 45           # a Pokemon's cry, when a task waits for it to end (the species' own length is not known here)
MAX_STEPS = 200000
ANIM_ATTACKER, ANIM_TARGET = 0, 1
ARG_RET = 7

# What a query task answers (src/battle_anim_*.c): task -> (argument it writes, domain of values; the first is the default).
# The default scenario is the player's Pokemon attacking the foe in a single battle outside a contest.
QUERIES = {
    'AnimTask_IsContest': (7, [0]),
    'AnimTask_IsTargetPlayerSide': (7, [0]),       # foe target: FALSE
    'AnimTask_GetAttackerSide': (7, [0]),          # GetBattlerSide(attacker): player = 0
    'AnimTask_GetTargetSide': (7, [1]),            # foe = 1
    'AnimTask_GetTargetIsAttackerPartner': (7, [0]),
    'AnimTask_IsPowerOver99': (15, [0, 1]),
    'AnimTask_IsFuryCutterHitRight': (7, [0, 1]),
    'AnimTask_GetFuryCutterHitCount': (7, [0, 1, 2, 3]),
    'AnimTask_GetFrustrationPowerLevel': (7, [0, 1, 2, 3]),
    'AnimTask_GetReturnPowerLevel': (7, [0, 1, 2, 3]),
    'AnimTask_GetSeismicTossDamageLevel': (7, [0, 1, 2]),
    'AnimTask_GetWeather': (7, [0, 1, 2, 3, 4]),
    'AnimTask_GetBattleTerrain': (0, [0, 1, 2, 3, 4, 5, 6, 7, 8]),
    'AnimTask_IsHealingMove': (7, [0, 1]),
}
SIDE_QUERIES = {'AnimTask_IsContest', 'AnimTask_IsTargetPlayerSide', 'AnimTask_GetAttackerSide', 'AnimTask_GetTargetSide',
                'AnimTask_GetTargetIsAttackerPartner'}
# The tasks that shake a battler (battle_anim_mon_movement.c, battle_anim_ground.c, battle_anim_fire.c): a hit when their battler
# argument names the target.
SHAKE_TASKS = {'AnimTask_ShakeMon', 'AnimTask_ShakeMon2', 'AnimTask_ShakeMonInPlace', 'AnimTask_ShakeAndSinkMon',
               'AnimTask_HorizontalShake'}
# Always the target (the C reads gBattleAnimTarget / ANIM_TARGET itself).
TARGET_SHAKE_TASKS = {'AnimTask_ShakeTargetBasedOnMovePowerOrDmg', 'AnimTask_ShakeTargetInPattern'}
HIT_SPRITE = re.compile(r'(HitSplat|FistFoot|ClawSlash|SlashSlice|HornHit|Scratch|SlamHit|CrossImpact|MegaPunchKick|'
                        r'IceCrystalHit|SludgeBombHit|Impact)')


class ScriptError(Exception):
    pass


def is_hit_task(name, v):
    """ML-12, one rule for both data files: a shake of any kind that acts on the TARGET marks the hit."""
    return (name in SHAKE_TASKS and v[0] == ANIM_TARGET) or name in TARGET_SHAKE_TASKS


def is_hit_sprite(template, anchor, v):
    """ML-12: a hit sprite anchored on the target, or aimed at it by its own argument (a hit splat's argument 2 picks the
    cell it is drawn on: FLY and DIG anchor theirs on the attacker and name the target there)."""
    if not HIT_SPRITE.search(template):
        return False
    return anchor == ANIM_TARGET or ('HitSplat' in template and v[2] == ANIM_TARGET)


def hit_for(move_power, hit):
    """ML-12: only a move whose data says it damages carries a hit; a status move (power 0: GLARE, SCARY FACE) none."""
    return hit if move_power > 0 else None


def normal_fade_frames(delay, start, end):
    """BeginNormalPaletteFade (palette.c): the frames until gPaletteFade.active is false again. deltaY is 2 (a negative delay
    adds its size to it and waits none); each step is two UpdatePaletteFade calls (the background half, then the sprite half)
    after `delay` waiting calls; the fade finishes with five more calls and one that clears `active`. The first step has no
    wait (delayCounter starts at delay)."""
    step = 2
    if delay < 0:
        step += -delay
        delay = 0
    n = -(-abs(end - start) // step)
    return 2 * (n + 1) + n * delay + 6 - 1


def task_frames(name, v):
    """The length of a visual task from its arguments `v` (padded with zeros), or None when the C code does not derive it from
    them. Each branch is the task's own code (src/battle_anim_*.c); the count is calls through the destroying one, plus one
    (see the header). Cmd_createvisualtask calls the task's function once itself (call 0, in the script's frame); RunTasks then
    calls whatever function is set from the same frame on (call 1 at the creation frame, call k at frame + k - 1). A task that
    destroys itself in the creation call is not counted at all (the count is raised after the call)."""
    if name in ('AnimTask_ShakeMon', 'AnimTask_ShakeMon2'):
        n, d = max(v[3], 1), v[4]
        # data[3] counts d down in calls 0..d-1; shake k is call d + (k - 1)(d + 1); the last one destroys the task.
        return d + (n - 1) * (d + 1)
    if name == 'AnimTask_ShakeMonInPlace':
        return (max(v[3], 1) - 1) * (v[4] + 1)          # the first shake is call 0 (data[3] starts at 0)
    if name == 'AnimTask_ShakeAndSinkMon':
        return max(v[4] - 1, 0)                         # --data[4] each call, from call 0
    if name == 'AnimTask_ShakeBattleTerrain':
        n, d = max(v[2], 1), v[3]
        return d + (n - 1) * (d + 1)
    if name == 'AnimTask_HorizontalShake' and v[1]:
        # No call 0 of the shake function: RunTasks calls it from the creation frame. It acts every second call: tMaxTime acts
        # in state 0, then four acts for each offset step down (offset v[1] + 3 - 1 .. 1); the call after the last act destroys.
        return 2 * v[2] + 8 * (v[1] + 3 - 1) + 1
    if name in ('AnimTask_BlendBattleAnimPal', 'AnimTask_BlendBattleAnimPalExclude'):
        d, i, t = v[1], v[2], v[3]
        return d + abs(t - i) * (d + 1)
    if name == 'AnimTask_BlendNonAttackerPalettes':      # the arguments move up one place first
        d, i, t = v[0], v[1], v[2]
        return d + abs(t - i) * (d + 1)
    if name in ('AnimTask_BlendColorCycle', 'AnimTask_BlendColorCycleExclude'):
        # Each blend is a BeginNormalPaletteFade. UpdatePaletteFade runs before RunTasks in a frame, so the task sees the fade
        # inactive in the frame it ends and starts the next one at once: the lengths of the fades add, less one frame each.
        d, n, init, target = v[1], v[2], v[3], v[4]
        total = 0
        for k in range(1, n + 1):
            if k == 1:
                s, e = 0, target
            elif k % 2 == 0:
                s, e = target, init
            else:
                s, e = init, target
            if k > 1 and n - k + 1 == 1:
                e = 0
            total += normal_fade_frames(d, s, e) - 1
        return total
    if name in ('AnimTask_TranslateMonElliptical', 'AnimTask_TranslateMonEllipticalRespectSide') and v[3] > 0:
        return v[3] * (256 >> min(max(v[4], 0), 5)) - 1  # 256 / 2^speed calls a loop, from call 0
    if name in ('AnimTask_InvertScreenColor', 'AnimTask_StartSlidingBg', 'AnimTask_BlendBackground'):
        return 0                                         # done in the creation call (DestroyAnimVisualTask at once)
    if name == 'AnimTask_ScaleMonAndRestore' and v[2] > 0:
        return 2 * v[2]                                  # no call 0: v[2] calls up, v[2] back, the last destroys
    return None


def sprite_frames(template, v):
    """The same for a sprite template whose code stops at a length its arguments give, or None. A sprite's callback is called
    once a frame by AnimateSprites from the creation frame (call 0 is in the creation frame, after the script); a
    SetCallbackToStoredInData6 hop only sets the next callback, so the stage it leads to starts one call later. The sprite is
    destroyed in call c; the script sees that at frame + c + 1, so the length is c + 1."""
    if template == 'gSimplePaletteBlendSpriteTemplate':
        return normal_fade_frames(v[1], v[2], v[3])
    if template == 'gComplexPaletteBlendSpriteTemplate':
        # blend k at call k(d + 1); after the last, d waits and one call that sees n == 0 and sets Step2; Step2 destroys.
        return (v[2] + 1) * (v[1] + 1) + 2
    if template == 'gShakeMonOrTerrainSpriteTemplate':
        # call 0 sets Step; calls 1..L count data[3] down; call L + 1 restores and destroys.
        return v[2] + 2
    if template in ('gHorizontalLungeSpriteTemplate', 'gVerticalDipSpriteTemplate'):
        # call 0 sets up, calls 1..D move; call D + 1 sees data[0] == 0 and sets the stored callback (Reverse...); call D + 2
        # reverses and sets TranslateSpriteLinearById again; calls D + 3 .. 2D + 2 move back; call 2D + 3 sets DestroyAnimSprite;
        # call 2D + 4 destroys.
        return 2 * v[0] + 5
    if template == 'gSlideMonToOriginalPosSpriteTemplate':
        return v[2] + 2                                  # call 0 sets Step; calls 1..D move; call D + 1 destroys
    if template in ('gSlideMonToOffsetSpriteTemplate', 'gSlideMonToOffsetAndBackSpriteTemplate'):
        # call 0 sets TranslateSpriteLinearByIdFixedPoint; calls 1..D move; call D + 1 sets the stored callback (Destroy, or
        # SlideMonToOffsetAndBack_End which destroys); call D + 2 destroys.
        return v[4] + 3
    if template == 'gBasicHitSplatSpriteTemplate':
        # call 0 starts the affine anim (set to begin) and AnimateSprite begins it in the same frame: an 8 frame command, then
        # END (anim 0), or a 0 frame command first (anims 1 to 3: one more call). ContinueAffineAnim sees delayCounter 8..1 in
        # calls 1..8, the END in call 9 (or 10), sets affineAnimEnded after the callback ran; the callback sees it one call
        # later and sets Destroy; the next call destroys: call 11 (anims 1 to 3: 12).
        return 12 if v[3] == 0 else 13
    return None


# ---------------------------------------------------------------------------------------------------------- the files
def load_defines(decomp):
    """Every simple `#define NAME value` of the headers the scripts use (numbers and other names)."""
    raw = {}
    for name in ('songs.h', 'battle_anim.h', 'battle.h', 'moves.h', 'sound.h'):
        p = decomp / 'include/constants' / name
        if not p.exists():
            continue
        for line in p.read_text(encoding='utf-8', errors='replace').splitlines():
            m = re.match(r'#define\s+(\w+)\s+(\(?[-+\w ()|<>~]+?\)?)\s*(//.*)?$', line)
            if m:
                raw[m.group(1)] = m.group(2).strip()
    raw.setdefault('TRUE', '1')
    raw.setdefault('FALSE', '0')
    return raw


class Env:
    def __init__(self, defines):
        self.raw = defines
        self.cache = {}

    def value(self, token, depth=0):
        """The integer a script token stands for, or None."""
        t = token.strip()
        if not t:
            return None
        if t in self.cache:
            return self.cache[t]
        v = None
        try:
            v = int(t.lstrip('+') if re.fullmatch(r'\+\d+', t) else t, 0)
        except ValueError:
            if re.fullmatch(r'\w+', t) and t in self.raw and depth < 8:
                v = self.value(self.raw[t], depth + 1)
            elif depth < 8 and re.fullmatch(r'[\w ()|+\-<>~]+', t):
                expr = re.sub(r'[A-Za-z_]\w*', lambda m: str(self.value(m.group(0), depth + 1)), t)
                if 'None' not in expr:
                    try:
                        v = int(eval(compile(ast.parse(expr, mode='eval'), '<d>', 'eval'), {'__builtins__': {}}))
                    except Exception:
                        v = None
        self.cache[t] = v
        return v


def song_names(decomp):
    """name -> number from songs.h (`#define SE_M_EMBER 144`)."""
    out = {}
    for line in (decomp / 'include/constants/songs.h').read_text(encoding='utf-8', errors='replace').splitlines():
        m = re.match(r'#define\s+((?:SE|MUS|PH)_\w+)\s+(\d+)\b', line)
        if m:
            out[m.group(1)] = int(m.group(2))
    return out


def made_sounds(decomp):
    """The numbers Setup renders (import_sound.py): every song-table entry not on the music player (player 0)."""
    out = set()
    n = 0
    for line in (decomp / 'sound/song_table.inc').read_text(encoding='utf-8', errors='replace').splitlines():
        m = re.match(r'\s*song\s+(\w+)\s*,\s*(\d+)\s*,\s*(\d+)', line)
        if m:
            if int(m.group(2)) != 0:
                out.add(n)
            n += 1
    return out, n


def game_song_names(sound_names_rs):
    """SONG_NAMES of src/sound_names.rs, in order."""
    text = pathlib.Path(sound_names_rs).read_text(encoding='utf-8')
    body = text[text.index('SONG_NAMES'):]
    return re.findall(r'^\s*"([A-Z0-9_]+)",', body, re.M)


# ---------------------------------------------------------------------------------------------------- sounds in C code
def playing_c_names(decomp):
    """Names of the sprite templates and functions (visual tasks) of src/battle_anim*.c whose code plays a sound
    (PlaySE*), directly or through a function it names (a callback it sets, a helper it calls). The tool reads none of
    these sounds: a move that creates one is flagged `sprite_sounds_unread` so a later step knows its cues are not whole."""
    funcs, templates = {}, {}
    for path in sorted((pathlib.Path(decomp) / 'src').glob('battle_anim*.c')):
        lines = path.read_text(encoding='utf-8', errors='replace').split('\n')
        i = 0
        while i < len(lines):
            m = re.match(r'^(?:static\s+)?[A-Za-z_][\w \*]*?\b(\w+)\([^;]*\)\s*$', lines[i])
            if m and i + 1 < len(lines) and lines[i + 1] == '{':
                j = i + 2
                while j < len(lines) and lines[j] != '}':
                    j += 1
                funcs[m.group(1)] = '\n'.join(lines[i + 2:j])
                i = j
            m = re.match(r'^(?:static\s+)?(?:const\s+)?struct SpriteTemplate (\w+)\s*=', lines[i])
            if m:
                j = i
                while j < len(lines) and lines[j].rstrip() != '};':
                    cb = re.search(r'\.callback\s*=\s*(\w+)', lines[j])
                    if cb:
                        templates[m.group(1)] = cb.group(1)
                    j += 1
            i += 1
    plays = {f for f, body in funcs.items() if re.search(r'\bPlaySE\w*\(', body)}
    names = set(funcs)
    refs = {f: (set(re.findall(r'\b\w+\b', body)) & names) - {f} for f, body in funcs.items()}
    changed = True
    while changed:
        changed = False
        for f, r in refs.items():
            if f not in plays and r & plays:
                plays.add(f)
                changed = True
    return {n for n in plays if not n.startswith('SoundTask_')} | {t for t, cb in templates.items() if cb in plays}


# ---------------------------------------------------------------------------------------------------------- the script
Op = collections.namedtuple('Op', 'cmd args line')


class Script:
    def __init__(self, text):
        self.ops = []
        self.labels = {}
        self.moves = []          # gBattleAnims_Moves entries in order
        table = None
        for no, line in enumerate(text.splitlines(), 1):
            line = line.split('@', 1)[0].rstrip()
            if not line.strip() or line.lstrip().startswith('#'):
                continue
            m = re.match(r'^(\w+)\s*::?\s*$', line)
            if m:
                label = m.group(1)
                table = label if label.startswith('gBattleAnims_') or label == 'gMovesWithQuietBGM' else None
                self.labels[label] = len(self.ops)
                continue
            body = line.strip()
            if table == 'gBattleAnims_Moves':
                m = re.match(r'\.4byte\s+(\w+)', body)
                if m:
                    self.moves.append(m.group(1))
                continue
            if body.startswith('.') or table is not None:
                continue
            m = re.match(r'(\w+)\s*(.*)$', body)
            if not m:
                continue
            args = [a.strip() for a in m.group(2).split(',')] if m.group(2).strip() else []
            self.ops.append(Op(m.group(1), args, no))


# ------------------------------------------------------------------------------------------------------------ the walk
class Cue(dict):
    pass


class Walk:
    """One run of a script: a move, a turn, a scenario. Returns cues, hit, length, the queries answered."""

    def __init__(self, script, env, songs, label, turn=0, answers=None, unread=()):
        self.s, self.env, self.songs = script, env, songs
        self.unread = unread     # names of sprite templates and tasks whose C code plays a sound this tool does not read
        self.users = set()       # the ones this walk created
        self.turn = turn
        self.answers = answers or {}
        self.frame = 0
        self.exact = True
        self.cues = []
        self.items = []          # (resume_frame, known) of live sprites and visual tasks
        self.sound_end = 0       # the frame the last sound task finishes
        self.bg_out = self.bg_in = 0
        self.args = {}           # gBattleAnimArgs the script itself set or a modelled task wrote
        self.queries = []        # (task, value, domain)
        self.hit = None
        self.two_turn = False
        self.turn_values = set()
        self.notes = []
        self.waits = []          # every waitforvisualfinish met: {frame, items, deciding_unread}
        self.pc = script.labels[label]
        self.ret = None
        self.label = label
        self.steps = 0

    # -- helpers
    def val(self, tok):
        v = self.env.value(tok)
        if v is None:
            raise ScriptError(f'line {self.op.line}: cannot read {tok!r}')
        return v

    def se(self, tok):
        name = tok.strip()
        if name not in self.songs:
            raise ScriptError(f'line {self.op.line}: unknown sound {name!r}')
        return name, self.songs[name]

    def cue(self, frame, se_tok, pan, via, **extra):
        name, number = self.se(se_tok)
        c = Cue(frame=int(frame), exact=self.exact, kind='se', se=name, number=number, pan=int(pan), via=via)
        c.update(extra)
        self.cues.append(c)

    def add_item(self, frames, known, name=None):
        self.items.append((self.frame + frames, known, name))

    def numbers(self, args):
        """A script's arguments as numbers, zero where one is left out or cannot be read (the lengths read none of those)."""
        out = []
        for tok in args:
            try:
                out.append(self.val(tok))
            except ScriptError:
                out.append(0)
        return out + [0] * 10

    def wait_items(self):
        """waitforvisualfinish: continue when every live sprite and task is done."""
        self.note_unread_decides(self.frame)
        if self.items:
            self.waits.append({'frame': self.frame, 'items': len(self.items),
                               'unread': sorted({i[2] or '?' for i in self.items if not i[1]})})
            self.frame = max(self.frame, max(i[0] for i in self.items))
        self.items = []

    def note_unread_decides(self, floor):
        """A sprite or task whose own length is not read (counted SPRITE_FRAMES) makes the time inexact only when that
        estimate is what decides it: when every read length and the frame already reach past it, the wait was set by
        read lengths (the unread ones are taken to be done by then, as the median says)."""
        if any(not i[1] for i in self.items):
            self.exact = False          # one estimated length makes everything after the wait an estimate

    # -- the run
    def run(self):
        ops = self.s.ops
        while True:
            self.steps += 1
            if self.steps > MAX_STEPS or self.pc >= len(ops):
                raise ScriptError(f'{self.label}: runs past the end or loops')
            self.op = op = ops[self.pc]
            self.pc += 1
            name, a = op.cmd, op.args
            fn = getattr(self, 'c_' + name, None)
            if fn is None:
                continue           # sprites' pictures, backgrounds, palettes, blends: no sound, no time
            if fn(a) == 'end':
                break
        self.finish()
        return self

    def jump(self, label):
        if label not in self.s.labels:
            raise ScriptError(f'line {self.op.line}: no label {label}')
        self.pc = self.s.labels[label]

    def finish(self):
        self.note_unread_decides(max(self.frame, self.sound_end))
        end = max([self.frame, self.sound_end] + [i[0] for i in self.items])
        self.length = end
        self.length_exact = self.exact
        self.cues.sort(key=lambda c: c['frame'])

    # -- time
    def c_delay(self, a):
        self.frame += self.val(a[0]) + DELAY_FRAMES

    def c_waitforvisualfinish(self, a):
        self.wait_items()

    def c_loadspritegfx(self, a):
        # Cmd_loadspritegfx: sAnimFramesToWait = 1, gAnimScriptCallback = WaitAnimFrameCount: what `delay 1` costs.
        self.frame += 1 + DELAY_FRAMES

    def c_waitbgfadeout(self, a):
        self.exact = False
        self.frame = max(self.frame, self.bg_out)

    def c_waitbgfadein(self, a):
        self.exact = False
        self.frame = max(self.frame, self.bg_in)

    def c_waitsound(self, a):
        self.exact = False        # a playing sound's own length is not known here (FireRed cuts it off at 90 frames)
        self.frame = max(self.frame, self.sound_end)

    def _fade(self, a):
        self.bg_out = self.frame + FADE_FRAMES
        self.bg_in = self.bg_out + FADE_FRAMES

    c_fadetobg = c_fadetobgfromset = c_restorebg = _fade

    def c_end(self, a):
        return 'end'

    # -- flow
    def c_call(self, a):
        self.ret = self.pc
        self.jump(a[0])

    def c_return(self, a):
        if self.ret is None:
            raise ScriptError(f'line {self.op.line}: return without call')
        self.pc = self.ret

    def c_goto(self, a):
        self.jump(a[0])

    def c_choosetwoturnanim(self, a):
        self.two_turn = True
        self.jump(a[1] if self.turn & 1 else a[0])

    def c_jumpifmoveturn(self, a):
        v = self.val(a[0])
        self.turn_values.add(v)
        if v == self.turn:
            self.jump(a[1])

    def c_jumpifcontest(self, a):
        pass                      # a battle, not a contest

    def c_setarg(self, a):
        self.args[self.val(a[0])] = self.val(a[1]) & 0xFFFF

    def c_jumpargeq(self, a):
        arg, want = self.val(a[0]), self.val(a[1])
        if arg not in self.args:
            raise ScriptError(f'line {self.op.line}: branch on argument {arg}, no task or setarg gave it')
        if self.args[arg] == want:
            self.jump(a[2])

    def c_jumpreteq(self, a):
        self.c_jumpargeq([str(ARG_RET), a[0], a[1]])

    def c_jumprettrue(self, a):
        self.c_jumpargeq([str(ARG_RET), '1', a[0]])

    def c_jumpretfalse(self, a):
        self.c_jumpargeq([str(ARG_RET), '0', a[0]])

    # -- sounds
    def pan(self, tok):
        return self.val(tok)

    def c_playsewithpan(self, a):
        self.cue(self.frame, a[0], self.pan(a[1]), 'playsewithpan')

    def c_playse(self, a):
        self.cue(self.frame, a[0], 0, 'playse')

    def c_setpan(self, a):
        self.notes.append({'frame': self.frame, 'setpan': self.val(a[0])})

    def c_stopsound(self, a):
        self.notes.append({'frame': self.frame, 'stopsound': True})

    def c_loopsewithpan(self, a):
        gap, times = self.val(a[2]), self.val(a[3])
        if times < 1:
            raise ScriptError(f'line {self.op.line}: loopsewithpan with no plays')
        self.cue(self.frame, a[0], self.pan(a[1]), 'loopsewithpan', count=times, gap=gap)
        self.sound_end = max(self.sound_end, self.frame + (times - 1) * gap)

    def c_waitplaysewithpan(self, a):
        w = self.val(a[2])
        self.cue(self.frame + w, a[0], self.pan(a[1]), 'waitplaysewithpan', delay=w)
        self.sound_end = max(self.sound_end, self.frame + w)

    def c_panse(self, a):
        start, to, step, d = self.pan(a[1]), self.pan(a[2]), abs(self.val(a[3])), self.val(a[4])
        steps = 0 if step == 0 or start == to else -(-abs(to - start) // step)
        frames = max(steps * (d + 1) - 1, 0)
        self.cue(self.frame, a[0], start, 'panse', pan_to=to, step=step, pan_delay=d, slide_frames=frames)
        self.sound_end = max(self.sound_end, self.frame + frames)

    c_panse_adjustnone = c_panse_adjustall = c_panse

    def c_createsoundtask(self, a):
        fn = getattr(self, 'sound_task_' + a[0], None)
        if fn is None:
            raise ScriptError(f'line {self.op.line}: sound task {a[0]} not read')
        fn(a[1:], 'createsoundtask ' + a[0])

    # -- the C sound tasks (src/battle_anim_sound_tasks.c), each as its code runs
    def sound_task_SoundTask_LoopSEAdjustPanning(self, a, via):
        se, src, dst, inc, plays, every, gap = a[0], self.pan(a[1]), self.pan(a[2]), abs(self.val(a[3])), \
            self.val(a[4]), self.val(a[5]), self.val(a[6])
        step = 0 if src == dst else (inc if src < dst else -inc)
        pan, c12, c10, left, end = src, gap, 0, plays, self.frame
        # The command calls the task once (frame F), then RunTasks calls it every frame from F: F, F, F + 1, ...
        for k in range(8192):
            f = self.frame + max(k - 1, 0)
            if c12 == gap:
                c12 = 0
                self.cue(f, se, pan, via)
                end = f
                left -= 1
                if left == 0:
                    break
            else:
                c12 += 1
            if c10 == every:
                c10 = 0
                pan = max(-64, min(63, pan + step))
            else:
                c10 += 1
        self.sound_end = max(self.sound_end, end)

    def sound_task_SoundTask_FireBlast(self, a, via):
        se1, se2 = a[0], a[1]
        pan, inc = -64, 2
        d10, d11, f = 10, 0, self.frame          # RunTasks runs Step1 from the command's own frame
        while True:
            d11 += 1
            if d11 == 111:
                break
            d10 += 1
            if d10 == 11:
                d10 = 0
                self.cue(f, se1, pan, via)
            pan = max(-64, min(63, pan + inc))
            f += 1
        f += 1
        d10, d11 = 5, 0
        while True:                                # Step2 from the next frame
            d10 += 1
            if d10 == 6:
                d10 = 0
                self.cue(f, se2, 63, via)
                d11 += 1
                if d11 == 2:
                    break
            f += 1
        self.sound_end = max(self.sound_end, f)

    def _task_se(self, a, via):
        self.cue(self.frame, a[0], self.pan(a[1]), via)

    sound_task_SoundTask_PlaySE1WithPanning = sound_task_SoundTask_PlaySE2WithPanning = _task_se

    def _cry(self, who, mode, frame, via, **extra):
        c = Cue(frame=int(frame), exact=self.exact, kind='cry', who='attacker' if who == ANIM_ATTACKER else 'target',
                mode=mode, via=via)
        c.update(extra)
        self.cues.append(c)

    def sound_task_SoundTask_PlayCryHighPitch(self, a, via):
        self._cry(self.val(a[0]), 'high_pitch', self.frame, via)

    def sound_task_SoundTask_PlayDoubleCry(self, a, via):
        who, kind = self.val(a[0]), self.val(a[1])
        names = ('growl_1', 'growl_2') if kind == self.env.value('DOUBLE_CRY_GROWL') else ('roar_1', 'roar_2')
        self._cry(who, names[0], self.frame, via)
        self._cry(who, names[1], self.frame + CRY_FRAMES, via, starts_when='the first cry has ended')
        self.exact = False
        self.add_item(2 * CRY_FRAMES, False)
        self.sound_end = max(self.sound_end, self.frame + 2 * CRY_FRAMES)

    def sound_task_SoundTask_PlayCryWithEcho(self, a, via):
        self._cry(ANIM_ATTACKER, 'echo_start', self.frame, via)
        self._cry(ANIM_ATTACKER, 'echo_end', self.frame + CRY_FRAMES, via, starts_when='the first cry has ended')
        self.exact = False
        self.add_item(2 * CRY_FRAMES, False)

    def sound_task_SoundTask_WaitForCry(self, a, via):
        self.add_item(CRY_FRAMES, False)

    def sound_task_SoundTask_AdjustPanningVar(self, a, via):
        pass                       # sets the pan a sprite's own sound reads; plays nothing itself

    # -- sprites and visual tasks
    def c_createsprite(self, a):
        tpl, anchor = a[0], a[1] if len(a) > 1 else ''
        if is_hit_sprite(tpl, self.env.value(anchor), self.numbers(a[3:])):
            self.mark_hit('sprite', tpl)
        if tpl in self.unread:
            self.users.add(tpl)
        frames = sprite_frames(tpl, self.numbers(a[3:]))
        if frames is None:
            self.add_item(SPRITE_FRAMES, False, tpl)
        else:
            self.add_item(frames, True, tpl)

    def mark_hit(self, kind, what):
        if self.hit is None:
            self.hit = {'frame': self.frame, 'exact': self.exact, 'by': kind, 'what': what}

    def c_createvisualtask(self, a):
        name, args = a[0], a[2:]
        if name in QUERIES:
            idx, domain = QUERIES[name]
            value = self.answers.get(name, domain[0])
            self.args[idx] = value
            self.queries.append((name, value, domain))
            return
        if name == 'AnimTask_GetRolloutCounter':
            idx = self.val(args[0])
            domain = [0, 1, 2, 3, 4]
            value = self.answers.get(name, 0)
            self.args[idx] = value
            self.queries.append((name, value, domain))
            return
        if name.startswith('SoundTask_'):
            fn = getattr(self, 'sound_task_' + name, None)
            if fn is None:
                raise ScriptError(f'line {self.op.line}: sound task {name} not read')
            fn(args, 'createvisualtask ' + name)
            return
        if name in self.unread:
            self.users.add(name)
        if is_hit_task(name, self.numbers(args)):
            self.mark_hit('shake', name)
        frames = task_frames(name, self.numbers(args))
        if frames is None:
            self.add_item(TASK_FRAMES, False, name)
        else:
            self.add_item(frames, True, name)


QUERY_NAMES = tuple(QUERIES) + ('AnimTask_GetRolloutCounter',)


def turn_plan(probe, walker_for_turn):
    """The turns a move has, and how the engine's turn number picks one: `choosetwoturnanim` has two (the turn's lowest bit);
    `jumpifmoveturn v` jumps away when the turn is v, so a walk of one turn sees only the values up to the first match: the
    values of all the move's checks are the union over the turns 0 to 5 (a move's turn counts up with its animations), and the
    turns are those values and the first one no check names (`value`). One function for the sounds and the screen tasks."""
    values = set(probe.turn_values)
    if not probe.two_turn:
        for t in range(1, 6):
            try:
                values |= walker_for_turn(t).run().turn_values
            except ScriptError:
                break
    if probe.two_turn:
        return [0, 1], 'bit'
    if values:
        default = 0
        while default in values:
            default += 1
        return sorted(values | {default}), 'value'
    return [None], None


def walk_move(script, env, songs, label, unread=(), users=None, info=None):
    """All turns of one move: [{turn, cues, hit, length, ...}]; plus its variants on the runtime queries."""
    users = set() if users is None else users
    probe = Walk(script, env, songs, label, unread=unread).run()
    turns, turn_by = turn_plan(probe, lambda t: Walk(script, env, songs, label, turn=t, unread=unread))
    if info is not None:
        info['turn_by'] = turn_by
    out = []
    for t in turns:
        w = Walk(script, env, songs, label, turn=t or 0, unread=unread).run()
        users |= w.users
        entry = describe(w)
        if t is not None:
            entry = dict(turn=t, **entry)
        variants = {}
        for q, value, domain in w.queries:
            if q in SIDE_QUERIES or len(domain) < 2:
                continue
            for other in domain:
                if other == value:
                    continue
                try:
                    v = Walk(script, env, songs, label, turn=t or 0, answers={q: other}, unread=unread).run()
                except ScriptError:
                    continue
                users |= v.users
                if v.cues != w.cues:
                    variants[f'{q}={other}'] = describe(v)
        if variants:
            entry['variants'] = variants
        out.append(entry)
    return out


def first_target_sound(cues):
    """The frame of the first cue panned at the target (pan 63): where a script puts the sound of the strike."""
    return next((c['frame'] for c in cues if c['kind'] == 'se' and c['pan'] == 63), None)


def describe(w):
    d = {'cues': [dict(c) for c in w.cues], 'first_target_sound': first_target_sound(w.cues),
         'hit': ({'frame': w.hit['frame'], 'exact': w.hit['exact'], 'by': w.hit['what']} if w.hit else None),
         'length': {'frame': w.length, 'exact': w.length_exact}}
    if w.notes:
        d['notes'] = w.notes
    return d


# --------------------------------------------------------------------------------------------------- added-move pairing
def target_class(t):
    """A common word for FireRed's MOVE_TARGET_* and Showdown's target strings."""
    t = t.upper().replace('MOVE_TARGET_', '')
    table = {
        'SELECTED': 'one', 'NORMAL': 'one', 'ANY': 'one', 'ADJACENTALLY': 'one', 'ADJACENTALLYORSELF': 'one',
        'ADJACENTFOE': 'one', 'RANDOMNORMAL': 'one', 'SCRIPTED': 'one', 'DEPENDS': 'one', 'USER_OR_SELECTED': 'one',
        'USER': 'self', 'SELF': 'self', 'ALLYTEAM': 'self', 'ALLIES': 'self',
        'BOTH': 'foes', 'ALLADJACENTFOES': 'foes', 'FOES_AND_ALLY': 'foes', 'ALLADJACENT': 'foes', 'ALL': 'foes',
        'OPPONENTS_FIELD': 'field', 'FOESIDE': 'field', 'ALLYSIDE': 'field',
        'RANDOM': 'one',
    }
    return table.get(t, 'one')


FR_EFFECT_STATUS = re.compile(r'(POISON|PARALYZE|SLEEP|CONFUSE|BURN|FREEZE|TOXIC|WILL_O|LEECH|CURSE|NIGHTMARE|ATTRACT|TORMENT|YAWN)')


def effect_class_firered(effect, power):
    e = effect.replace('EFFECT_', '')
    if re.search(r'(RESTORE_HP|SOFTBOILED|MORNING_SUN|SYNTHESIS|MOONLIGHT|REST|HEAL|ABSORB|DREAM_EATER|LEECH_SEED|DRAIN)', e):
        return 'heal'
    # D-1280 (Q3): a move that sets the weather pairs with one that sets the weather (SNOWSCAPE and CHILLY RECEPTION with HAIL), apart from the other field effects.
    if re.search(r'(WEATHER|RAIN_DANCE|SUNNY_DAY|SANDSTORM|HAIL)', e):
        return 'weather'
    if re.search(r'(SPIKES|REFLECT|LIGHT_SCREEN|MIST|SAFEGUARD|MUD_SPORT|WATER_SPORT|'
                 r'GRAVITY|TRICK_ROOM)', e):
        return 'field'
    if power == 0:
        if re.search(r'_UP', e) or e in ('ATTACK_UP', 'DEFENSE_UP', 'SWORDS_DANCE', 'CALM_MIND', 'BULK_UP', 'DRAGON_DANCE',
                                         'MINIMIZE', 'HARDEN', 'AGILITY', 'AMNESIA', 'COSMIC_POWER', 'CURSE'):
            return 'stat_up'
        if re.search(r'_DOWN', e):
            return 'stat_down'
        if FR_EFFECT_STATUS.search(e):
            return 'status'
        return 'other'
    return 'damage'


def effect_class_showdown(row, power):
    keys = row['keys']
    if keys & {'heal', 'drain'}:
        return 'heal'
    if 'weather' in keys:
        return 'weather'
    if keys & {'sideCondition', 'terrain', 'pseudoWeather', 'slotCondition'}:
        return 'field'
    if power == 0:
        if 'boosts' in keys:
            return 'stat_up' if row['target'] in ('self', 'allyTeam', 'allies') else 'stat_down'
        if keys & {'status', 'volatileStatus'}:
            return 'status'
        return 'other'
    return 'damage'


def parse_showdown(moves_ts):
    """id -> {contact, target, keys} for each entry of Showdown's data/moves.ts (the file the data steps pin)."""
    out = {}
    cur = None
    for line in pathlib.Path(moves_ts).read_text(encoding='utf-8').splitlines():
        m = re.match(r'^\t(\w+): \{$', line)
        if m:
            cur = {'contact': False, 'target': 'normal', 'keys': set(), 'status': False, 'flags': ''}
            out[m.group(1)] = cur
            continue
        if cur is None:
            continue
        if line == '\t},':
            cur = None
            continue
        if line == '\t\tcategory: "Status",':
            cur['status'] = True
        m = re.match(r'^\t\tflags: \{(.*)\}', line)
        if m:
            cur['flags'] = m.group(1)
        if re.search(r'\bheal\(', line):
            cur['keys'].add('heal')
        m = re.match(r'^\t\t(\w+)[:(]', line)
        if m:
            cur['keys'].add(m.group(1))
        m = re.match(r'^\t\ttarget: "(\w+)"', line)
        if m:
            cur['target'] = m.group(1)
        if re.match(r'^\t\tflags: \{.*\bcontact: 1', line):
            cur['contact'] = True
    return out


def limb_of(mid, sd):
    """What a move strikes with, or None: a move that borrows a look borrows one of the same (BUG-5e1a7bce). `sd` is its Showdown
    entry: the punch and bite flags are its own; the rest is the move's name. A status move strikes with nothing."""
    if sd and sd.get('status'):
        return None
    words = set(mid[5:].split('_'))
    flags = sd.get('flags', '') if sd else ''
    if 'punch: 1' in flags or words & {'PUNCH', 'ARM', 'FIST'}:
        return 'fist'
    if 'bite: 1' in flags or words & {'BITE', 'FANG'}:
        return 'bite'
    for limb, named in (('kick', {'KICK', 'STOMP'}), ('tail', {'TAIL'}), ('head', {'HEAD', 'HEADBUTT'})):
        if words & named:
            return limb
    return None


def move_features(battle_all, modern, showdown):
    """id -> features of the recipe-deciding data: category, contact, target, effect class, type, power."""
    feats = {}
    for mid, row in modern['moves'].items():
        b = battle_all['moves'][mid]
        feats[mid] = dict(id=mid, limb=limb_of(mid, showdown.get(mid[5:].replace('_', '').lower())), category=row['category'], contact='FLAG_MAKES_CONTACT' in (b['flags'] or []),
                          target=target_class(b['target']), effect=effect_class_firered(b['effect'], row['power']),
                          type=row['type_name'], power=row['power'], num=battle_all_number(battle_all, mid))
    for mid, row in modern['added_moves'].items():
        sd = showdown[row['showdown']]
        feats[mid] = dict(id=mid, limb=limb_of(mid, sd), category=row['category'], contact=sd['contact'], target=target_class(sd['target']),
                          effect=effect_class_showdown(sd, row['power']), type=row['type_name'], power=row['power'],
                          num=row['num'])
    return feats


def battle_all_number(battle_all, mid):
    return list(battle_all['moves']).index(mid)


def distance(a, b, recipe_of=None):
    """The nearest-move rule, written once: smaller is nearer, compared in this order: [the look recipe, once L1's
    recipes exist], the limb the move strikes with (`limb_of`), the effect kind (a heal pairs with a heal, a field effect with a field effect, a stat change with
    one), category, contact, target, type, then the difference in power, then the lower move number."""
    head = () if recipe_of is None else (recipe_of[a['id']] != recipe_of[b['id']],)
    return head + (a.get('limb') is not None and a.get('limb') != b.get('limb'), a['effect'] != b['effect'], a['category'] != b['category'], a['contact'] != b['contact'],
                   a['target'] != b['target'], a['type'] != b['type'], abs(a['power'] - b['power']), b['num'])


MISMATCH_NAMES = ('effect', 'category', 'contact', 'target', 'type')


# D-1280 (design GEN9-EIGHT-MOVES question 4): the two added moves whose nearest-by-rule pairing reads wrongly (the rule gives SHED TAIL
# SING and COMEUPPANCE GUILLOTINE) are paired by hand with the FireRed move that does the same thing on screen. Every other pairing stays the rule's.
BY_HAND = {
    'MOVE_SHED_TAIL': ('MOVE_SUBSTITUTE', 'by hand: SHED TAIL makes a SUBSTITUTE for the one that comes in, as SUBSTITUTE does'),
    'MOVE_COMEUPPANCE': ('MOVE_COUNTER', 'by hand: COMEUPPANCE pays back the last hit, as COUNTER does'),
}


def pair_added(feats, firered_ids, recipe_of=None):
    """Each move FireRed lacks -> the nearest FireRed move that has cues. PLUG IN STEP L1 HERE: when its row generator is
    merged, pass `recipe_of` = {move id: the recipe name L1 gives that move} for all 536 moves; the recipe then decides
    first and the rule below only breaks ties inside one recipe (nothing else changes: the file is regenerated)."""
    out = {}
    for mid, f in feats.items():
        if mid in firered_ids:
            continue
        # D-1280 (design GEN9-EIGHT-MOVES question 4): a pair named by hand wins over the rule, with its reason.
        best = BY_HAND[mid][0] if mid in BY_HAND else min(firered_ids, key=lambda o: distance(f, feats[o], recipe_of))
        g = feats[best]
        miss = [n for n, k in zip(MISMATCH_NAMES, (f['effect'] != g['effect'], f['category'] != g['category'],
                                                   f['contact'] != g['contact'], f['target'] != g['target'],
                                                   f['type'] != g['type'])) if k]
        out[mid] = {'like': best, 'miss': miss, 'power_gap': abs(f['power'] - g['power']),
                    'reason': BY_HAND[mid][1] if mid in BY_HAND else
                              f'nearest FireRed move by effect kind, category, contact, target, type, power: '
                              f'{"differs in " + ", ".join(miss) if miss else "same in all five"}; '
                              f'power {f["power"]} against {g["power"]}'}
    return out


def weakest(pairs, n=20):
    """The n least close pairings: most differing keys first, then the larger power gap."""
    return sorted(pairs.items(), key=lambda kv: (-len(kv[1]['miss']), -kv[1]['power_gap'], kv[0]))[:n]


# ------------------------------------------------------------------------------------------------------------- the file
def build(decomp, data_dir, showdown_ts, overrides_path, sound_names_rs, strict=True):
    decomp = pathlib.Path(decomp)
    script = Script((decomp / 'data/battle_anim_scripts.s').read_text(encoding='utf-8', errors='replace'))
    env = Env(load_defines(decomp))
    songs = song_names(decomp)
    made, _count = made_sounds(decomp)
    names = game_song_names(sound_names_rs)
    for n, number in songs.items():
        if number < len(names) and names[number] != n:
            raise ScriptError(f'songs.h {n}={number} but sound_names.rs holds {names[number]}')
    overrides = json.loads(pathlib.Path(overrides_path).read_text(encoding='utf-8')) if overrides_path and pathlib.Path(overrides_path).exists() else {}
    battle_all = json.loads((pathlib.Path(data_dir) / 'battle_all.json').read_text(encoding='utf-8'))
    modern = json.loads((pathlib.Path(data_dir) / 'modern.json').read_text(encoding='utf-8'))
    unread = playing_c_names(decomp)
    moves, failures = {}, {}
    for i, label in enumerate(script.moves):
        if label in ('Move_NONE', 'Move_COUNT') or not label.startswith('Move_'):
            continue
        mid = 'MOVE_' + label[5:]
        try:
            users = set()
            info = {}
            turns = walk_move(script, env, songs, label, unread, users, info)
        except ScriptError as e:
            failures[mid] = str(e)
            continue
        # ML-12: a status move carries no hit (the one rule, hit_for, also makes move-screen-tasks.json's).
        power = battle_all['moves'][mid]['power']
        for turn in turns:
            turn['hit'] = hit_for(power, turn['hit'])
            for variant in turn.get('variants', {}).values():
                variant['hit'] = hit_for(power, variant['hit'])
        entry = {'source': 'script', 'script': label, 'sprite_sounds_unread': bool(users), 'turns': turns}
        if info.get('turn_by'):
            entry['turn_by'] = info['turn_by']
        if users:
            entry['unread_by'] = sorted(users)
        classes = {c['via'].split(' ')[0] for t in turns for c in t['cues']}
        if not classes:
            entry['source'] = 'none'
        elif classes <= {'createsoundtask', 'createvisualtask'}:
            entry['source'] = 'task'
        moves[mid] = entry
    if failures:
        raise ScriptError('scripts not read: ' + '; '.join(f'{k}: {v}' for k, v in sorted(failures.items())))
    for mid, ov in overrides.items():
        if mid not in moves:
            raise ScriptError(f'override for {mid}, which is not a FireRed move')
        base = moves[mid]
        if len(ov['turns']) != len(base['turns']):
            raise ScriptError(f'override for {mid}: {len(ov["turns"])} turns, the script has {len(base["turns"])}')
        turns = []
        for t, o in zip(base['turns'], ov['turns']):
            cues = []
            for c in o['cues']:
                name, number = c['se'], songs.get(c['se'])
                if number is None:
                    raise ScriptError(f'override for {mid}: unknown sound {name}')
                cue = {'frame': c['frame'], 'exact': False, 'kind': 'se', 'se': name, 'number': number, 'pan': c['pan'],
                       'via': 'override'}
                cue.update({k: v for k, v in c.items() if k not in cue})
                cues.append(cue)
            cues.sort(key=lambda c: c['frame'])
            t = dict(t, cues=cues)
            t['first_target_sound'] = first_target_sound(cues)
            turns.append(t)
        moves[mid] = {'source': 'override', 'script': base['script'], 'reason': ov['reason'], 'turns': turns, **({'turn_by': base['turn_by']} if 'turn_by' in base else {}),
                      'sprite_sounds_unread': bool(base.get('unread_by')) and not ov.get('sprite_sounds_read')}
    feats = move_features(battle_all, modern, parse_showdown(showdown_ts))
    firered_ids = [m for m in moves if moves[m]['source'] != 'none']
    pairs = pair_added(feats, firered_ids)
    named_pairs(pairs, borrowed(), firered_ids)
    for mid, p in pairs.items():
        like = moves[p['like']]
        moves[mid] = {'source': 'pairing', 'like': p['like'], 'reason': p['reason'],
                      'sprite_sounds_unread': like['sprite_sounds_unread'], 'turns': like['turns'],
                      **({'turn_by': like['turn_by']} if 'turn_by' in like else {})}
    build.pairs = pairs
    return moves, made, songs, feats


def borrowed(path=ROOT / 'tools/move_borrow.json'):
    """tools/move_borrow.json: {move: {like (a FireRed move; absent = its own), rgb}}."""
    return json.loads(path.read_text(encoding='utf-8'))['moves']


def named_pairs(pairs, table, firered_ids):
    """An added move the table names a FireRed move for calls that one, not the nearest by its features."""
    for mid, row in table.items():
        like = row.get('like')
        if not like:
            continue
        if mid not in pairs or like not in firered_ids:
            raise ScriptError(f'move_borrow.json: {mid} -> {like} is not an added move borrowing a FireRed move')
        pairs[mid] = {'like': like, 'reason': 'named in tools/move_borrow.json'}


def check(moves, made, expected_moves):
    """The tool's own checks: every move has a cue and every sound number is one the game makes."""
    problems = []
    for mid in expected_moves:
        if mid not in moves:
            problems.append(f'{mid}: no entry')
            continue
        e = moves[mid]
        for t in e['turns']:
            if not any(True for _ in t['cues']):
                problems.append(f'{mid}: a turn has no cue')
            for c in t['cues']:
                if c['kind'] == 'se' and c['number'] not in made:
                    problems.append(f'{mid}: sound {c["se"]} ({c["number"]}) is not one Setup makes')
        for v in [x for t in e['turns'] for x in t.get('variants', {}).values()]:
            for c in v['cues']:
                if c['kind'] == 'se' and c['number'] not in made:
                    problems.append(f'{mid}: variant sound {c["se"]} is not one Setup makes')
    return problems


def report(moves):
    by = collections.Counter(e['source'] for e in moves.values())
    taskish = sorted(m for m, e in moves.items() if e['source'] == 'script'
                     and any(c['via'].startswith(('createsoundtask', 'createvisualtask')) for t in e['turns'] for c in t['cues']))
    return by, taskish


def write(moves, path, source_note):
    doc = collections.OrderedDict()
    doc['about'] = ('FireRed\'s own sounds per move, read by tools/move_sounds.py from data/battle_anim_scripts.s. frame: 60 a '
                    'second from the start of the move\'s animation; exact false = a best estimate (see the tool\'s header); '
                    'pan: raw script pan, -64 the attacker\'s side and 63 the target\'s (mirrored by the game when the foe '
                    'attacks, FireRed\'s BattleAnimAdjustPanning); loop: count plays every gap frames; slide: pan_to by step '
                    'every pan_delay + 1 frames; a move with two turns lists each turn. Never edit: regenerate.')
    doc['source'] = source_note
    doc['frame_rate'] = FRAME_RATE
    doc['moves'] = collections.OrderedDict(sorted(moves.items(), key=lambda kv: kv[0]))
    lines = ['{']
    for k in ('about', 'source', 'frame_rate'):
        lines.append(f'{json.dumps(k)}: {json.dumps(doc[k])},')
    lines.append('"moves": {')
    items = list(doc['moves'].items())
    for i, (k, v) in enumerate(items):
        lines.append(f'{json.dumps(k)}: {json.dumps(v, separators=(",", ":"))}' + (',' if i + 1 < len(items) else ''))
    lines.append('}}')
    pathlib.Path(path).write_bytes(('\n'.join(lines) + '\n').encode('utf-8'))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('--decomp', default=str(ROOT / 'reference/pokefirered'))
    ap.add_argument('--data', default=game_data.data_dir(ROOT), help='the folder with battle_all.json and modern.json (the data steps: FR3D_GAME_DATA, else data/)')
    ap.add_argument('--showdown', default=str(ROOT / 'reference/pokemon-showdown/data/moves.ts'))
    ap.add_argument('--overrides', default=str(ROOT / 'tools/move_sounds_overrides.json'))
    ap.add_argument('--sound-names', default=str(ROOT / 'src/sound_names.rs'))
    ap.add_argument('--weakest', type=int, default=0, help='print the N least close pairings')
    ap.add_argument('--out', default=str(ROOT / 'data/move-sounds.json'))
    args = ap.parse_args()
    moves, made, songs, feats = build(args.decomp, args.data, args.showdown, args.overrides, args.sound_names)
    problems = check(moves, made, list(feats))
    by, taskish = report(moves)
    print(f'{len(moves)} moves: ' + ', '.join(f'{k} {v}' for k, v in sorted(by.items())))
    print(f'{len(taskish)} script moves also hold cues from a C sound task')
    print(f'{sum(1 for e in moves.values() if e["sprite_sounds_unread"])} moves create sprites or tasks whose C code plays sounds not read')
    if args.weakest:
        for mid, p in weakest(build.pairs, args.weakest):
            print(f'  {mid} -> {p["like"]}: {p["reason"]}')
    if problems:
        print('PROBLEMS:')
        for p in problems:
            print('  ' + p)
        sys.exit(1)
    write(moves, args.out, 'data/battle_anim_scripts.s, src/battle_anim_sound_tasks.c, include/constants/songs.h, sound/song_table.inc of the pokefirered decompilation')
    print('wrote', args.out)


if __name__ == '__main__':
    main()
