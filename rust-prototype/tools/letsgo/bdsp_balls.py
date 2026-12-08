"""Brilliant Diamond's own models of the seven balls Let's Go has none for (SAFARI, NET, DIVE, NEST, REPEAT, TIMER, LUXURY): the facts
the ball stage is built on, read from the player's own RomFS (research: the ball model is Characters/objects/ob02NN_00, NN the ball's
item number, which the game builds as `objects/ob02{0:D2}_00`).

usage: python -I tools/letsgo/bdsp_balls.py <Brilliant Diamond RomFS root>        prints the facts as JSON

Per ball: its bones, its meshes, and its clips in the order the prefab's animation player holds them (`_animationPlayer._clips`, what a
sequence's DprModelAnimationPlayIndex `index` counts). Per capture sequence (Battle/btlv/waza/sequence ee101 to ee110): every
ModelCreateBall, DprModelAnimationPlayIndex and ModelSetAnimationSpeed, with its frame. Nothing is written; nothing of the game is copied.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

# The seven balls, by FireRed's item number (include/constants/items.h), which is also Brilliant Diamond's ball id.
BALLS = [(5, 'safari'), (6, 'net'), (7, 'dive'), (8, 'nest'), (9, 'repeat'), (10, 'timer'), (11, 'luxury')]
# The capture sequences: the throw and the catch (ee101), the shakes (ee102 to ee104), caught (ee105), broken out (ee106), the critical
# capture (ee110).
SEQUENCES = ['ee101', 'ee102', 'ee103', 'ee104', 'ee105', 'ee106', 'ee110']
MODEL_COMMANDS = ('ModelCreateBall', 'DprModelAnimationPlayIndex', 'ModelSetAnimationSpeed', 'ModelDelete')


def assistant(romfs):
    return os.path.join(romfs, 'Data', 'StreamingAssets', 'AssetAssistant')


def ball_path(romfs, ball):
    return os.path.join(assistant(romfs), 'Characters', 'objects', 'ob02%02d_00' % ball)


def read_ball(romfs, ball):
    """{bones, meshes, clips: [(name, seconds)]} of one ball's bundle; a missing bundle or player stops, named."""
    import UnityPy
    path = ball_path(romfs, ball)
    if not os.path.exists(path):
        raise SystemExit('ball %d: %s is not in the RomFS' % (ball, path))
    env = UnityPy.load(path)
    by_id = {o.path_id: o for o in env.objects}
    names = {o.path_id: o.read_typetree()['m_Name'] for o in env.objects if o.type.name == 'GameObject'}
    players = [o.read_typetree() for o in env.objects if o.type.name == 'MonoBehaviour']
    players = [t['_animationPlayer'] for t in players if '_animationPlayer' in t]
    if len(players) != 1:
        raise SystemExit('ball %d: %d animation players in its prefab, not one' % (ball, len(players)))
    clips = []
    for ref in players[0]['_clips']:
        if ref['m_PathID'] == 0:
            break          # the list's unused slots
        tt = by_id[ref['m_PathID']].read_typetree()
        clips.append((tt['m_Name'], float(tt['m_MuscleClip']['m_StopTime']) - float(tt['m_MuscleClip']['m_StartTime'])))
    meshes = sorted(o.read_typetree()['m_Name'] for o in env.objects if o.type.name == 'Mesh')
    return dict(bones=sorted(names.values()), meshes=meshes, clips=clips)


def read_sequence(romfs, name):
    """[(frame, command, {value name: [values]})] of the active ball commands of one sequence, by frame."""
    import UnityPy
    path = os.path.join(assistant(romfs), 'Battle', 'btlv', 'waza', 'sequence', name)
    if not os.path.exists(path):
        raise SystemExit('sequence %s: %s is not in the RomFS' % (name, path))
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


def facts(romfs):
    return dict(balls={key: read_ball(romfs, n) for n, key in BALLS},
                sequences={s: read_sequence(romfs, s) for s in SEQUENCES})


def main(argv):
    if len(argv) != 1:
        print(__doc__)
        return 2
    print(json.dumps(facts(argv[0]), indent=1))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
