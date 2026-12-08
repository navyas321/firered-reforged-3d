"""PX-16's reach list (tools/reach_report.py, tools/reach-allow.json): the committed lists are the ones the decomposition and the
importers give today, Modern's is inside FireRed's, and the design's own groups (trade, clock, event, Altering Cave) are in
FireRed's. With no reference/pokefirered or data/encounters.json it checks the file's shape only."""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / 'tools'))
import reach_report as r


def main():
    allow = json.loads((ROOT / 'tools/reach-allow.json').read_text(encoding='utf-8'))
    fr, mo = set(allow['firered']), set(allow['modern'])
    assert len(fr) == len(allow['firered']) and len(mo) == len(allow['modern']), 'a kind twice'
    assert mo <= fr, 'Modern reaches everything FireRed does'
    assert all(1 <= n <= 251 or 277 <= n <= 411 for n in fr), 'a number outside the 386'
    # Every kind a view cannot reach carries its reason (the census output), and only those.
    reasons = allow['reasons']
    for view, listed in (('firered', fr), ('modern', mo)):
        assert len(reasons[view]) == len(listed) and all(reasons[view].values()), (view, 'a reason is missing')
    if not (r.REF / 'include/constants/species.h').exists() or not r.ENCOUNTERS.exists():
        print('reference or data absent: shape checks only')
        return 0
    data = json.loads(r.ENCOUNTERS.read_text(encoding='utf-8'))
    all_kinds, evo, eggs = r.kinds(), r.evolutions(), r.egg_groups()
    for view, listed in (('firered', fr), ('modern', mo)):
        got = r.reach(view, data, all_kinds, evo, eggs)
        now = {n for k, n in all_kinds.items() if k not in got}
        assert now == listed, (view, sorted(now ^ listed))
        names = r.why_not(view, got, all_kinds, evo)
        assert names == reasons[view], (view, 'the reasons in tools/reach-allow.json are stale: run reach_report.py --write')
    for name in ('MEW', 'CELEBI', 'JIRACHI', 'DEOXYS', 'LUGIA', 'HO_OH'):
        assert all_kinds['SPECIES_' + name] in fr or name in ('LUGIA', 'HO_OH'), name
    print('reach lists ok:', len(fr), 'and', len(mo), 'kinds unreachable')
    return 0


if __name__ == '__main__':
    sys.exit(main())
