"""Brilliant Diamond's own models of the seven balls Let's Go has none for (SAFARI, NET, DIVE, NEST, REPEAT, TIMER, LUXURY), read from the
player's own RomFS: the model is Characters/objects/ob02NN_00, NN the ball's item number, which the game builds as `objects/ob02{0:D2}_00`.

usage: python -I tools/letsgo/bdsp_balls.py <Brilliant Diamond RomFS root> <models folder>      writes ball_<key>/ball_<key>.glb
       python -I tools/letsgo/bdsp_balls.py <Brilliant Diamond RomFS root> --facts            prints the facts below as JSON

bdsp_import.py runs write_balls after the Pokemon. Each ball becomes models/ball_<key>/ball_<key>.glb with its own bones and meshes (read as a
Pokemon's are: bdsp_unity.read_meshes) and the nine clips the battle looks up by name (src/battle_stage.rs BALL_CLIP_NAMES), cut from the
ball's own clips at the times Brilliant Diamond's capture sequences play them (Battle/btlv/waza/sequence, `_groupData[].Commands`):

  Absorb  ee101_ball_anim from the start of ee101's first play (frame 28) to the frame the sequence speeds it up (ModelSetAnimationSpeed,
          frame 48): the lid open while the Pokemon goes in (the sequence hides it at frame 45).
  Close   ee101_ball_anim from there to the frame ee101 plays its next clip (frame 55), at the sequence's speeds: the lid shuts.
  Fall    ee101_ball_anim from ee101's third play's startTime (1.5 s) to its end: the drop to the ground and the bounces.
  Rock1..3  ee102, ee103 and ee104's first play: its clip from its startTime to its end (one shake each).
  Click   ee105's first play: its clip from its startTime to its end (the catch).
  Wait    the clip ee101 plays at frame 55 (waitball): the ball at rest.
  Open    entryball01 whole: the send-out (the game's code plays it, no sequence: the lid opens from shut, the ball at the model's origin).
          ee106 (a break-out) only deletes the ball in Brilliant Diamond, so the break-out shows this opening too, as in Let's Go.

A sequence runs at SEQUENCE_RATE frames a second: at that rate ee101's speed-up (frame 48, 20 frames into the play) falls on a key of the
lid's curves (0.6667 s, after which the lid opens wider and shuts), and the clip is shut by frame 55 (1.0667 s). cut_at_key checks the Absorb
end is a key time of the clip on every ball; one that is not stops the ball, named.

Let's Go's files are not read here, nothing of the game is copied or printed; each ball that cannot be read is listed and the rest go on.
"""
import copy
import hashlib
import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

# The seven balls, by FireRed's item number (include/constants/items.h), which is also Brilliant Diamond's ball id.
BALLS = [(5, 'safari'), (6, 'net'), (7, 'dive'), (8, 'nest'), (9, 'repeat'), (10, 'timer'), (11, 'luxury')]
# The capture sequences: the throw and the catch (ee101), the shakes (ee102 to ee104), caught (ee105), broken out (ee106), the critical
# capture (ee110).
SEQUENCES = ['ee101', 'ee102', 'ee103', 'ee104', 'ee105', 'ee106', 'ee110']
MODEL_COMMANDS = ('ModelCreateBall', 'DprModelAnimationPlayIndex', 'ModelSetAnimationSpeed', 'ModelDelete')
SEQUENCE_RATE = 30.0
OPEN_CLIP = 'entryball01'
# The names the battle looks the clips up by (src/battle_stage.rs BALL_CLIP_NAMES), in its order.
ROLES = ('Absorb', 'Open', 'Fall', 'Rock1', 'Rock2', 'Rock3', 'Close', 'Click', 'Wait')


class BallError(ValueError):
    """A ball or sequence whose data does not have the shape the cut above reads."""


def assistant(romfs):
    return os.path.join(romfs, 'Data', 'StreamingAssets', 'AssetAssistant')


def ball_path(romfs, ball):
    return os.path.join(assistant(romfs), 'Characters', 'objects', 'ob02%02d_00' % ball)


def read_sequence(romfs, name):
    """[(frame, command, {value name: [values]})] of the active ball commands of one sequence, by frame."""
    import bdsp_unity
    UnityPy, _ = bdsp_unity._unitypy()      # (its stand-in for the sound module UnityPy imports, which Setup does not ship)
    path = os.path.join(assistant(romfs), 'Battle', 'btlv', 'waza', 'sequence', name)
    if not os.path.exists(path):
        raise BallError('sequence %s: %s is not in the RomFS' % (name, path))
    out = []
    for o in UnityPy.load(path).objects:
        if o.type.name != 'MonoBehaviour':
            continue
        tt = o.read_typetree()
        for group in tt.get('_groupData') or []:
            for c in group['Commands']:
                m = c['Macro']
                if c['IsActive'] and m['Name'] in MODEL_COMMANDS:
                    out.append((c['StartFrame'], m['Name'], {v['Name']: v['Values'] for v in m['Values']}))
    return sorted(out, key=lambda x: x[0])


def plays(commands):
    """[(frame, clip index, startTime)] of a sequence's DprModelAnimationPlayIndex commands, by frame."""
    return [(f, int(v['index'][0]), float(v['startTime'][0])) for f, name, v in commands if name == 'DprModelAnimationPlayIndex']


def speeds(commands):
    """[(frame, speed)] of a sequence's ModelSetAnimationSpeed commands, by frame."""
    return [(f, float(v['speed'][0])) for f, name, v in commands if name == 'ModelSetAnimationSpeed']


def clip_time(play, speed_changes, frame):
    """The clip's own time at sequence frame `frame` of a play (frame, index, startTime) that began at or before it: its startTime and each
    frame since at the speed last set (1 until a ModelSetAnimationSpeed at or after the play's frame says otherwise), SEQUENCE_RATE a second."""
    start_frame, _, t = play
    if frame < start_frame:
        raise BallError('frame %d is before the play at frame %d' % (frame, start_frame))
    for f in range(start_frame, frame):
        speed = 1.0
        for at, s in speed_changes:
            if start_frame <= at <= f:
                speed = s
        t += speed / SEQUENCE_RATE
    return t


def cut(clip, start, stop, what):
    """The clip played from `start` to `stop` of its own time (a copy; the samples and the glTF times start at `start`). Raises when the span is
    not inside the clip."""
    if not (clip.start <= start <= stop <= clip.stop):
        raise BallError('%s: %.4f-%.4f s is not inside %s (%.4f-%.4f s)' % (what, start, stop, clip.name, clip.start, clip.stop))
    out = copy.copy(clip)
    out.start, out.stop = start, stop
    return out


def f32(x):
    return struct.unpack('<f', struct.pack('<f', x))[0]


def is_key_time(clip, t):
    """True when t, as the float the clip's keys are stored in, is the time of one of its streamed keys."""
    return any(f32(t) == f32(k) for ks in clip.key_t for k in ks)


def role_spans(seqs):
    """{role: (clip index or clip name, start, stop or None for the clip's end)} from the capture sequences' commands ({name: read_sequence}).
    Raises when a sequence does not have the plays the cut reads (module doc)."""
    p101, s101 = plays(seqs['ee101']), speeds(seqs['ee101'])
    if len(p101) != 3 or p101[0][1] != p101[2][1]:
        raise BallError('ee101 plays %r: not one capture clip, a resting clip and the capture clip again' % (p101,))
    up = [f for f, _ in s101 if p101[0][0] < f < p101[1][0]]
    if not up:
        raise BallError('ee101 sets no speed between its first two plays: the end of the absorb is not marked')
    capture = p101[0][1]
    absorb_end = clip_time(p101[0], s101, up[0])
    spans = dict(Absorb=(capture, p101[0][2], absorb_end), Close=(capture, absorb_end, clip_time(p101[0], s101, p101[1][0])),
                 Fall=(capture, p101[2][2], None), Wait=(p101[1][1], p101[1][2], None), Open=(OPEN_CLIP, 0.0, None))
    for role, seq in (('Rock1', 'ee102'), ('Rock2', 'ee103'), ('Rock3', 'ee104'), ('Click', 'ee105')):
        ps = plays(seqs[seq])
        if not ps:
            raise BallError('%s plays no clip' % seq)
        spans[role] = (ps[0][1], ps[0][2], None)
    return spans


def player_clips(B, cab):
    """The ball's clips in the order of its prefab's animation player (`_animationPlayer._clips`, what a sequence's `index` counts), as
    bdsp_clips.Clip; an unused slot (path id 0) is None and keeps its place."""
    import bdsp_clips as bc
    import bdsp_unity as bu
    players = [(o, B.typetree(o)['_animationPlayer']) for o in B.of_type('MonoBehaviour')
               if bu.cab_of(o.assets_file.name) == cab and '_animationPlayer' in B.typetree(o)]
    if len(players) != 1:
        raise BallError('%d animation players in the prefab, not one' % len(players))
    owner, player = players[0]
    out = []
    for ref in player['_clips']:
        o = B.ref(owner, ref)
        if o is None and ref['m_PathID']:
            raise BallError('the animation player names a clip in a bundle that is not loaded')
        out.append(bc.Clip(B.typetree(o)) if o is not None else None)
    return out


def ball_clips(clips, spans):
    """{role: (code, cut clip)} for write_model. code: the source clip's name and the span cut from it."""
    by_name = {c.name: c for c in clips if c is not None}
    chosen = {}
    for role in ROLES:
        src, start, stop = spans[role]
        if isinstance(src, str):
            if src not in by_name:
                raise BallError('%s: the ball has no clip %s' % (role, src))
            clip = by_name[src]
        else:
            if not 0 <= src < len(clips) or clips[src] is None:
                raise BallError('%s: the ball\'s animation player has no clip %d' % (role, src))
            clip = clips[src]
        stop = clip.stop if stop is None else stop
        if role == 'Absorb' and not is_key_time(clip, stop):
            raise BallError('the absorb ends at %.4f s of %s, not a key of the clip: the sequence rate %r does not fit' % (stop, clip.name, SEQUENCE_RATE))
        chosen[role] = ('%s %.4f-%.4f' % (clip.name, start, stop), cut(clip, start, stop, role))
    return chosen


def read_ball(romfs, ball, spans):
    """One ball's (skeleton, meshes, materials, clips, report), as bdsp_reader.write_model takes them."""
    import bdsp_clips as bc
    import bdsp_reader as br
    import bdsp_unity as bu
    path = ball_path(romfs, ball)
    if not os.path.isfile(path):
        raise BallError('%s is not in the RomFS' % path)
    files = [path]
    B = bu.Bundles(files)
    more = bu.declared_dependency_files(assistant(romfs), B, files)      # the shared `shaders` bundle its materials point into
    if more:
        files += more
        B = bu.Bundles(files)
    if B.unresolved_material_cabs():
        raise BallError('its materials point into bundles that are not loaded: %s' % sorted(B.unresolved_material_cabs()))
    animators = {bu.cab_of(o.assets_file.name) for o in B.of_type('Animator')} & bu.bundle_cabs(path)
    if len(animators) != 1:
        raise BallError('the prefab holds %d Animators' % len(animators))
    cab = animators.pop()
    trs = bu.transforms(B, cab)
    chosen = ball_clips(player_clips(B, cab), spans)
    wait = chosen['Wait'][1]
    rest0 = wait.sample(wait.start)
    sk = br.Skeleton(trs, rest0.get(bc.crc_path(br.SKELETON_ROOT), {}).get('scale'))
    ctx = bu.prefab_context(romfs, B, cab, trs, rest0)
    report = dict(materials=[], undrawn_submeshes=[])
    meshes, materials = bu.read_meshes(B, cab, sk, ctx, report)
    if not meshes:
        raise BallError('no mesh could be read')
    return sk, meshes, materials, chosen, report


def make_ball(romfs, models, n, name, spans):
    """One ball's model written into <models>/<name>: its manifest entry and report. Module level: a ball short of memory is made again in a
    process of its own (model_records.alone)."""
    import bdsp_reader as br
    sk, meshes, materials, chosen, rep = read_ball(romfs, n, spans)
    data, clips = br.write_model(sk, meshes, materials, chosen)
    br.parse_glb(data)
    folder = os.path.join(models, name)
    os.makedirs(folder, exist_ok=True)
    glb = os.path.join(folder, name + '.glb')
    with open(glb + '.tmp', 'wb') as f:      # renamed into place: a film set's ball is a hard link of an older set's
        f.write(data)
    os.replace(glb + '.tmp', glb)
    entry = dict(key=name, file='models/%s/%s.glb' % (name, name), sha256=hashlib.sha256(data).hexdigest(), source='bdsp',
                 bdsp_bundle='Characters/objects/ob02%02d_00' % n, clips=sorted(chosen), clip_speed=[0, 0, 0], moves='static')
    return entry, dict(rep, clips=clips)


def write_balls(romfs, models):
    """Writes models/ball_<key>/ball_<key>.glb for each of the seven balls. Returns (manifest entries, {key: why it failed}, {key: report}).
    A sequence that cannot be read fails every ball, named; one ball that cannot be read fails only that ball."""
    import bdsp_stages as st
    import model_records
    entries, failed, reports = [], {}, {}
    of = {'ball_' + key: st.stamp_of([n, key]) for n, key in BALLS}
    stood = {name: st.kept(models, name, of[name]) for name in of}
    spans = None
    if not all(stood.values()):
        try:
            spans = role_spans({s: read_sequence(romfs, s) for s in ('ee101', 'ee102', 'ee103', 'ee104', 'ee105')})
        except BallError as e:
            return [], {'ball_' + key: 'sequences: %s' % e for _, key in BALLS}, {}
    for n, key in BALLS:
        name = 'ball_' + key
        if stood[name]:
            entries.append(stood[name]['entry'])
            reports[name] = stood[name]['report']
            continue
        try:
            entry, report = model_records.alone('Brilliant Diamond %s' % name, make_ball, romfs, models, n, name, spans)
            entries.append(entry)
            reports[name] = report
            st.keep(models, name, of[name], dict(entry=entry, report=report))
        except MemoryError:
            raise      # BUG-aa84dea0: twice short of memory ends the stage, named
        except Exception as e:
            failed[name] = '%s: %s' % (type(e).__name__, e)
    return entries, failed, reports


def ball_facts(romfs, ball):
    """{bones, meshes, clips: [(name, seconds)]} of one ball's bundle; a missing bundle or player stops, named."""
    import bdsp_unity
    UnityPy, _ = bdsp_unity._unitypy()      # (its stand-in for the sound module UnityPy imports, which Setup does not ship)
    path = ball_path(romfs, ball)
    if not os.path.exists(path):
        raise BallError('ball %d: %s is not in the RomFS' % (ball, path))
    env = UnityPy.load(path)
    by_id = {o.path_id: o for o in env.objects}
    names = {o.path_id: o.read_typetree()['m_Name'] for o in env.objects if o.type.name == 'GameObject'}
    players = [o.read_typetree() for o in env.objects if o.type.name == 'MonoBehaviour']
    players = [t['_animationPlayer'] for t in players if '_animationPlayer' in t]
    if len(players) != 1:
        raise BallError('ball %d: %d animation players in its prefab, not one' % (ball, len(players)))
    clips = []
    for ref in players[0]['_clips']:
        if ref['m_PathID'] == 0:
            clips.append(None)
            continue
        tt = by_id[ref['m_PathID']].read_typetree()
        clips.append((tt['m_Name'], float(tt['m_MuscleClip']['m_StopTime']) - float(tt['m_MuscleClip']['m_StartTime'])))
    meshes = sorted(o.read_typetree()['m_Name'] for o in env.objects if o.type.name == 'Mesh')
    return dict(bones=sorted(names.values()), meshes=meshes, clips=clips)


def facts(romfs):
    return dict(balls={key: ball_facts(romfs, n) for n, key in BALLS},
                sequences={s: read_sequence(romfs, s) for s in SEQUENCES})


def main(argv):
    if len(argv) != 2:
        print(__doc__)
        return 2
    if argv[1] == '--facts':
        print(json.dumps(facts(argv[0]), indent=1))
        return 0
    entries, failed, reports = write_balls(argv[0], argv[1])
    print(json.dumps(dict(written=[e['key'] for e in entries], failed=failed,
                          clips={k: {r: c['code'] for r, c in v['clips'].items()} for k, v in reports.items()}), indent=1))
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
