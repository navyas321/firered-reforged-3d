"""Let's Go's send-out and entrance cameras, one track of frames each, for assets/letsgo/battle/waiting.json (`views`).

An event sequence (bin/battle/waza/sequence/ee<n>.bseq) plays a clip of bin/battle/waza/camera for its first frames and then sends
the camera on with the moves' own `camera_to` steps. Both are told from the Pokemon the event is about, as it stands and faces (a
reading: its `camera_to` places are the moves', and every clip's middle line passes by that Pokemon). Here they are baked into one track,
so the game plays it as it plays any clip."""
import math
import os

SEQUENCES = ('bin', 'battle', 'waza', 'sequence')
CAMERAS = ('bin', 'battle', 'waza', 'camera')
# (name, event, the shape in the clip's name). The ball's clip has a shape for each build of Pokemon; no sequence names any but SM,
# and the three others taken here differ from it in how high and far the camera stands.
VIEWS = [('out_ours_' + s, 410, s) for s in ('SS', 'SM', 'MM', 'L')] + [('out_theirs', 420, None), ('out_ours_2', 450, None),
                                                                       ('out_theirs_2', 460, None), ('legend', 330, None)]
# A catch's cameras are the catching screen's own (app/capture/game/motion/cam), one for each beat of the ball: its fall, its three
# shakes and the click. Their places are told from the spot the ball lands on (a reading: they look at a ball's height there).
CAPTURE = ('bin', 'archive', 'capture', 'capture_game.gfpak')
CATCHES = [('catch_fall', 'cap_cam_01_fall'), ('catch_rock1', 'cap_cam_02_yure01'), ('catch_rock2', 'cap_cam_03_yure02'),
           ('catch_rock3', 'cap_cam_04_yure03'), ('catch_click', 'cap_cam_05_success')]
LEGEND_ANCHOR, FEET = 2, 0      # the point of the one it is told from: the legendaries' clip looks at its middle
NODES = {15: 0.4}               # how far above the feet a `camera_to` node stands, metres (a reading)


def aim(eye, look):
    """The turn (x, y, z, w) of a camera at `eye` that looks at `look` (it looks along -z unturned)."""
    d = [b - a for a, b in zip(eye, look)]
    n = math.sqrt(sum(v * v for v in d)) or 1.0
    d = [v / n for v in d]
    about, up = math.atan2(-d[0], -d[2]) / 2, math.asin(max(-1.0, min(1.0, d[1]))) / 2
    return [math.cos(about) * math.sin(up), math.sin(about) * math.cos(up), -math.sin(about) * math.sin(up), math.cos(about) * math.cos(up)]


def mixed(a, b, k):
    """`k` of the way from the turn `a` to `b`, the short way round."""
    if sum(x * y for x, y in zip(a, b)) < 0:
        b = [-v for v in b]
    out = [x + (y - x) * k for x, y in zip(a, b)]
    n = math.sqrt(sum(v * v for v in out)) or 1.0
    return [v / n for v in out]


def bake(clip, start, moves, end):
    """Frames 0 to `end` (60 a second): the clip from frame `start` (its first frame held before, its last after), then each of `moves`
    [(from, to, eye, look, lens)] eased to from where the camera is."""
    fovs = clip['fov'] if isinstance(clip['fov'], list) else [clip['fov']]
    n = len(clip['position'])
    out, held, begun = dict(fps=60, position=[], rotation=[], fov=[]), None, None
    moves = sorted(moves, key=lambda m: m[0])
    for f in range(end + 1):
        under = [m for m in moves if m[0] <= f]
        if not under:
            i = max(0, min(f - start, n - 1))
            held = (clip['position'][i], clip['rotation'][i], fovs[min(i, len(fovs) - 1)])
            pose = held
        else:
            at, to, eye, look, lens = under[-1]
            if begun is None or begun[0] is not under[-1]:
                begun = (under[-1], held or (clip['position'][0], clip['rotation'][0], fovs[0]))
            k = min(1.0, (f - at) / max(1, to - at))
            k = k * k * (3 - 2 * k)
            was = begun[1]
            pose = ([a + (b - a) * k for a, b in zip(was[0], eye)], mixed(was[1], aim(eye, look), k), was[2] + (lens - was[2]) * k)
            held = pose
        out['position'].append([round(v, 4) + 0.0 for v in pose[0]])
        out['rotation'].append([round(v, 5) + 0.0 for v in pose[1]])
        out['fov'].append(round(pose[2], 4))
    return out


def view(name, shape, event, camera):
    """One made view: `event` is its event's camera {stem, start, moves, end, throw, appear}, `camera(stem)` gives a clip's frames."""
    stem = event['stem'].replace('_SM_CAM', '_%s_CAM' % shape) if shape else event['stem']
    track = bake(camera(stem), event['start'], event['moves'], event['end'])
    return dict(track, name=name, avoid=[], anchor=LEGEND_ANCHOR if name == 'legend' else FEET, throw=event['throw'], appear=event['appear'])


def views(event, camera):
    """The made views, `event(number)` giving an event's camera."""
    return [view(name, shape, event(number), camera) for name, number, shape in VIEWS]


def capture(read):
    """The catch's views, `read(stem)` giving a clip of the catching screen; one that does not read is left out and said."""
    out = []
    for name, stem in CATCHES:
        try:
            out.append(dict(read(stem), name=name, avoid=[]))
        except Exception as e:
            print('battle: no view %s: %s' % (name, e))
    return out


def from_capture(romfs, camera_of):
    """The catch's views from the player's catching screen pack, `camera_of(bytes, stem)` reading a clip; none without the pack."""
    path = os.path.join(romfs, *CAPTURE)
    if not os.path.isfile(path):
        return []
    import gfpak
    files, hashes = gfpak.read(path), gfpak.name_hashes(path)
    return capture(lambda stem: camera_of(files[hashes[gfpak.fnv1a64(stem + '.gfbcama')]][1], stem))


def lowest(steps):
    """`steps` without those that have a twin of the same moment and a lower number (the moves' own rule, moves/FORM.md `variant`)."""
    return [s for s in steps if not any(o['do'] == s['do'] and o['at'] == s['at'] and o.get('variant', 0) < s.get('variant', 0) for o in steps)]


def read_event(romfs, number):
    """What `views` asks of event `number`, from its sequence; ValueError where it names no clip."""
    import lg_timeline
    from moves import lg
    with open(os.path.join(romfs, *SEQUENCES, 'ee%03d.bseq' % number), 'rb') as f:
        data = f.read()
    named = None
    for r in lg_timeline.parse(data)[2]:
        at = r.params.find(lg_timeline.CAMERA_DIR.encode())
        if at >= 0:
            named = (r.start, r.params[at + len(lg_timeline.CAMERA_DIR):].split(b'\0')[0].decode('latin-1'))
            break
    if not named:
        raise ValueError('ee%03d names no camera clip' % number)
    move = lg.read(data, number)
    moves, end, throw, appear = [], move['end'], 0, 0
    for s in lowest(move['steps']):
        if s['do'] == 'camera_to':
            up = NODES.get(s.get('node'), 0.0)
            eye, look = [[p[0] / 100, p[1] / 100 + up, p[2] / 100] for p in (s['pos'], s['look'])]
            moves.append((s['at'], s['to'], eye, look, math.radians(s['fov'])))
        elif s['do'] == 'camera_reset':
            end = min(end, s['at'])         # the event gives the camera back
        elif s['do'] == 'sound' and s.get('cue', '').endswith('_ball_throw'):
            throw = s['at']
        elif s['do'] == 'sound' and s.get('cue', '').endswith('_poke_apperance'):
            appear = s['at']
    return dict(stem=named[1].rsplit('.', 1)[0], start=named[0], moves=[m for m in moves if m[0] < end], end=int(end), throw=throw, appear=appear)


def write(romfs, camera):
    """The views from the player's files, `camera(folder, stem)` reading a clip; one that does not read is left out and said."""
    def clip(stem):
        folder, _, leaf = stem.rpartition('/')
        return camera(os.path.join(romfs, *CAMERAS, folder), leaf)

    out = []
    for name, number, shape in VIEWS:
        try:
            out.append(view(name, shape, read_event(romfs, number), clip))
        except Exception as e:
            print('battle: no view %s: %s' % (name, e))
    return out
