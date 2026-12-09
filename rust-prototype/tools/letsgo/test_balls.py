"""The ball import and the game agree (0.11.0 W-2): the clip names the importer writes are the clip names the stage looks
up, and the ball keys it makes are the keys the stage chooses by ball. No Let's Go file is read: the tables are read from
the importer and from src/battle_stage.rs as text.

usage: python tools/letsgo/test_balls.py
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)


def stage_source():
    return open(os.path.join(ROOT, 'src', 'battle_stage.rs'), encoding='utf-8').read()


def test_clip_names_match_the_stage():
    import import_letsgo_balls as balls
    src = stage_source()
    m = re.search(r'pub\(super\) const BALL_CLIP_NAMES: \[&str; (\d+)\] = \[(.*?)\];', src, re.S)
    assert m, 'battle_stage.rs lists the ball clips it looks up (BALL_CLIP_NAMES)'
    names = re.findall(r'"([A-Za-z0-9]+)"', m.group(2))
    assert int(m.group(1)) == len(names)
    assert sorted(names) == sorted(balls.BALL_CLIPS), (names, list(balls.BALL_CLIPS))


def test_ball_keys_match_the_stage():
    import import_letsgo_balls as balls
    import bdsp_balls
    src = stage_source()
    m = re.search(r'fn ball_key\(ball: u16, has: impl Fn\(&str\) -> bool\) -> &\'static str \{(.*?)\n\}', src, re.S)
    assert m, 'battle_stage.rs chooses a ball model by the ball item (ball_key)'
    keys = set(re.findall(r'"(ball_[a-z]+)"', m.group(1)))
    assert keys == {'ball_' + kind for kind, _ in balls.BALLS} | {'ball_' + kind for _, kind in bdsp_balls.BALLS}, keys
    # FireRed's item numbers (include/constants/items.h): MASTER 1, ULTRA 2, GREAT 3, POKE 4, PREMIER 12.
    for number, key in ((1, 'ball_master'), (2, 'ball_ultra'), (3, 'ball_great'), (4, 'ball_poke'), (12, 'ball_premier')):
        assert re.search(r'\b%d\s*=>\s*"%s"' % (number, key), m.group(1)) or number == 4, (number, key)
    # Brilliant Diamond's seven (include/constants/items.h: SAFARI 5, NET 6, DIVE 7, NEST 8, REPEAT 9, TIMER 10, LUXURY 11): each item
    # number draws its own model, number by number, as bdsp_balls.BALLS names them.
    for number, kind in bdsp_balls.BALLS:
        assert re.search(r'\b%d\s*=>\s*Some\("ball_%s"\)' % (number, kind), m.group(1)), (number, kind)


def test_every_ball_pack_is_a_thing_pack():
    import import_letsgo_balls as balls
    assert [k for k, _ in balls.BALLS][0] == 'poke', 'the POKE BALL first: its pack holds the clips every ball plays'
    assert all(p.startswith('ob0') and '_00_' in p for _, p in balls.BALLS)


def test_real_clip_lengths_match_the_director():
    """With your own Let's Go files (FIRERED_LETSGO_ROMFS): each ball clip is as many frames of 60 a second as the
    director's beat for it lasts (src/battle_director.rs)."""
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        print('skipped: FIRERED_LETSGO_ROMFS is not set')
        return
    import import_letsgo_balls as balls
    director = open(os.path.join(ROOT, 'src', 'battle_director.rs'), encoding='utf-8').read()
    one = {name: int(re.search(r'const %s: f32 = (\d+)\. / 60\.;' % const, director).group(1))
           for name, const in (('Absorb', 'ABSORB_SECS'), ('Open', 'OPEN_SECS'), ('Fall', 'FALL_SECS'), ('Click', 'CLICK_SECS'))}
    rocks = [int(x) for x in re.search(r'const ROCK_SECS: \[f32; 3\] = \[(.*?)\];', director).group(1).replace('. / 60.', '').split(',')]
    clips = balls.ball_clips(balls.pack_path(romfs, balls.BALLS[0][1]))
    for name, frames in one.items():
        assert clips[name]['frames'] == frames, (name, clips[name]['frames'], frames)
    for i, frames in enumerate(rocks):
        assert clips['Rock%d' % (i + 1)]['frames'] == frames
    assert all(c['fps'] == 60 for c in clips.values())


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)
