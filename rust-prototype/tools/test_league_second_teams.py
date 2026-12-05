"""The League's second teams (ROAD 0.24.0) against the pinned FireRed source: each of the five League rooms switches to its *_2 trainer
exactly where FireRed does (call_if_set FLAG_SYS_CAN_LINK_WITH_RS), that flag is set in Celio's scene after the SAPPHIRE, the numbers
mega_teams::SECOND_TEAMS holds are the *_2 trainers' own, and the Rust tests' parties (levels of the ace) are the source's.
Reads reference/pokefirered (or FIRERED_REF); with neither it checks mega_teams.rs's own shape only."""
import os, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REF = Path(os.environ.get('FIRERED_REF') or ROOT / 'reference' / 'pokefirered')
RS = (ROOT / 'src' / 'mega_teams.rs').read_text(encoding='utf-8')
ROOMS = {'LoreleisRoom': 'ELITE_FOUR_LORELEI', 'BrunosRoom': 'ELITE_FOUR_BRUNO', 'AgathasRoom': 'ELITE_FOUR_AGATHA', 'LancesRoom': 'ELITE_FOUR_LANCE',
         'ChampionsRoom': 'CHAMPION'}
ACE = {735: 66, 736: 68, 737: 70, 738: 72, 739: 75, 740: 75, 741: 75}

def main():
    second = [int(n) for n in re.search(r'SECOND_TEAMS: \[u16; 7\] = \[([^\]]*)\]', RS)[1].split(',')]
    assert second == [735, 736, 737, 738, 739, 740, 741], second
    # The Mega list (ROAD 0.24.0: one Mega each, the first team's): a row for each second team but LANCE's (738, his three-form draw), the form of
    # its trainer's first team (410 to 412 and 438 to 440).
    rows = dict(re.findall(r'Row \{ trainer: (\d+), form: "(\w+)"', RS.split('pub const TEAMS', 1)[1].split('];', 1)[0]))
    for second, first in ((735, 410), (736, 411), (737, 412), (739, 438), (740, 439), (741, 440)):
        assert rows.get(str(second)) == rows.get(str(first)) and rows.get(str(first)), (second, rows.get(str(second)), rows.get(str(first)))
    assert '738' not in rows and 'is_lance' in RS, "LANCE's second team draws like his first"
    if not (REF / 'include' / 'constants' / 'opponents.h').exists():
        print('reference/pokefirered absent: shape checks only')
        return 0
    ids = dict((n, int(v)) for n, v in re.findall(r'#define\s+(TRAINER_\w+)\s+(\d+)', (REF / 'include/constants/opponents.h').read_text(encoding='utf-8')))
    names = ['TRAINER_ELITE_FOUR_LORELEI_2', 'TRAINER_ELITE_FOUR_BRUNO_2', 'TRAINER_ELITE_FOUR_AGATHA_2', 'TRAINER_ELITE_FOUR_LANCE_2',
             'TRAINER_CHAMPION_REMATCH_SQUIRTLE', 'TRAINER_CHAMPION_REMATCH_BULBASAUR', 'TRAINER_CHAMPION_REMATCH_CHARMANDER']
    assert [ids[n] for n in names] == second
    for room, key in ROOMS.items():
        s = (REF / 'data' / 'maps' / ('PokemonLeague_' + room) / 'scripts.inc').read_text(encoding='utf-8')
        assert 'call_if_unset FLAG_SYS_CAN_LINK_WITH_RS' in s and 'call_if_set FLAG_SYS_CAN_LINK_WITH_RS' in s, room
        rematch = re.findall(r'trainerbattle_no_intro (TRAINER_\w+)', s.split('_EventScript_Rematch::', 1)[1] if '_EventScript_Rematch::' in s else '')
        if room != 'ChampionsRoom':
            assert rematch and rematch[0] == 'TRAINER_' + key + '_2', (room, rematch)
    celio = (REF / 'data/maps/OneIsland_PokemonCenter_1F/scripts.inc').read_text(encoding='utf-8')
    assert re.search(r'special SetPostgameFlags\s+setflag FLAG_SYS_CAN_LINK_WITH_RS', celio), 'the flag is set when the SAPPHIRE is delivered'
    trainers = (REF / 'src/data/trainers.h').read_text(encoding='utf-8')
    parties = (REF / 'src/data/trainer_parties.h').read_text(encoding='utf-8')
    for name, number in zip(names, second):
        party = re.search(r'\[%s\]\s*=\s*\{.*?\.party\s*=\s*\w+\((sParty_\w+)\)' % name, trainers, re.S)[1]
        body = re.search(party + r'\[\] = \{(.*?)\};', parties, re.S)[1]
        levels = [int(l) for l in re.findall(r'\.lvl = (\d+)', body)]
        assert levels[-1] == ACE[number], (name, levels)
        assert len(levels) == (5 if number < 739 else 6), (name, levels)
    print('the League\'s second teams match the pinned source')
    return 0

if __name__ == '__main__':
    sys.exit(main())
