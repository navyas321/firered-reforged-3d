"""Who an update with no reader left unlevelled, and the Setup row that makes them again (review of work/named-maps-parallel, finding 1).

Setup's importers of 1.1.0, 1.2.0 and 1.2.1 ran an update whose named maps had NO reader outside the named set (update_plan gives no readers, so no
Cascade) with edge-early on and a clause (`n in base_entries`) that sent a map starting at its neighbour's edge signal to a folder whose height file
the run had just cleared: that map was made with its border to the neighbour not levelled. Which maps: every map named by such an update that has a
neighbour before it in the table that the update names too (it may start at that neighbour's signal). The rows of 1.2.2 make most of them again;
the row `update-levelling-heal` names the others. The list is computed here from the rows and the neighbour graph, never typed twice."""
import glob
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402

RECIPES = os.path.join(HERE, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery')
HEAL = 'update-levelling-heal'
SHIPPED = ['1.0.0', '1.1.0', '1.2.0', '1.2.1']      # releases whose rows an update may carry; the importer with the clause shipped in the last three


def rows():
    out = []
    for p in glob.glob(os.path.join(RECIPES, '*.json')):
        if not p.endswith('_group.json'):
            out.append(json.load(open(p, encoding='utf-8')))
    return out


def named_by(ats, skip=()):
    """The maps the rows at `ats` name; None when one of them is a whole-group row (all areas, or a stage): such an update is a whole import."""
    names = set()
    for r in rows():
        if r.get('at') in ats and r['id'] not in skip:
            a = r['areas']
            if not isinstance(a, list) or any(x in ('kit', 'battle', 'spawns') for x in a):
                return None
            names |= set(a)
    return names


def unlevelled(named, whole, maps):
    """The maps of an update that names `named` that may have been made with a border not levelled: none when the update has readers (a Cascade runs
    and edge-early is off), else each named map made in a part with a named neighbour before it."""
    wider = f.with_dependents(sorted(named), whole, maps)
    if [m for m in wider if m not in named]:
        return set()
    place = {m: i for i, m in enumerate(whole)}
    parts = {m for m in named if m in place}
    return {m for m in parts if any(n in parts and place[n] < place[m] for n in f.neighbours_of(m, maps))}


def hit_by_earlier_updates():
    maps = f.world()
    whole = f.field_order(None)[1]
    hit = set()
    for to in range(1, len(SHIPPED)):          # Setup 1.1.0, 1.2.0, 1.2.1
        for frm in range(-1, to):              # installed: before 1.0.0 (-1) or one of the releases before this Setup's
            ats = set(SHIPPED[frm + 1:to + 1])
            named = named_by(ats)
            if named is not None:
                hit |= unlevelled(named, whole, maps)
    return hit


def test_the_row_names_exactly_the_maps_earlier_updates_may_have_left_unlevelled_that_the_other_rows_of_1_2_2_do_not_make():
    hit = hit_by_earlier_updates()
    others = named_by({'1.2.2'}, skip=(HEAL,))
    assert others is not None
    row = [r for r in rows() if r['id'] == HEAL]
    assert row, 'the row %s is missing' % HEAL
    assert row[0]['at'] == '1.2.2'
    assert sorted(row[0]['areas']) == sorted(hit - others), (sorted(row[0]['areas']), sorted(hit - others))


def test_the_rule_finds_the_maps_of_a_made_up_update_and_nothing_when_a_reader_stays_out():
    maps = {m: dict(id=m, connections=[dict(map=n) for n in nb], warps=[]) for m, nb in (('a', ['b']), ('b', ['a', 'c']), ('c', ['b']), ('d', ['c']))}
    orig = f.fill_sources
    f.fill_sources = lambda mid, maps_, order=None: [c['map'] for c in maps_[mid]['connections']]
    try:
        whole = ['a', 'b', 'c', 'd']
        assert unlevelled({'a', 'b', 'c', 'd'}, whole, maps) == {'b', 'c', 'd'}, 'every dependent named: no reader, so each map with a named map before it'
        assert unlevelled({'a', 'b'}, whole, maps) == set(), 'c reads b and is no named map: a Cascade runs, edge-early is off'
    finally:
        f.fill_sources = orig
