"""The run names every zone the game would refuse or choke on (the game's own rules, world_zone.rs `taken` and `map_noting`)."""
import json

from world import takes


def put(world, name, cells, layer=None, **more):
    (world / 'zones').mkdir(parents=True, exist_ok=True)
    (world / 'layers').mkdir(exist_ok=True)
    zone = dict(zone=name, kind='room', origin=[0, 0], width=len(cells[0]), height=len(cells), cells=cells, heights=[[0] * len(cells[0])] * len(cells),
                doors=[], joins=[])
    zone.update(more)
    (world / 'zones' / (name + '.json')).write_text(json.dumps(zone))
    if layer is not None:
        (world / 'layers' / (name + '.json')).write_text(json.dumps(dict(zone=name, firered=name, **layer)))


def door(cell, to, arrive=(0, 0)):
    return dict(cells=[list(cell)], to=to, arrive=list(arrive))


def said_of(world):
    said = []
    takes.report(str(world), said.append)
    return said


def test_a_sound_world_has_none_and_a_meadow_its_layer_opens_is_walked(tmp_path):
    put(tmp_path, 'home', ['..', '##'], layer={}, doors=[door((0, 0), 'meadow')])
    put(tmp_path, 'meadow', ['##'], layer=dict(open=[[0, 0], [1, 0]]), shut=[[0, 0], [1, 0]])
    put(tmp_path, 'pen', ['##'], shut=[[0, 0]])      # no place of FireRed's: the game takes its start as it is
    assert said_of(tmp_path) == ['world: zones the game would refuse or choke on: 0']
    # a zone no place of FireRed's holds is left out by the game and costs nothing: named, not counted
    put(tmp_path, 'closed', ['##'])
    assert said_of(tmp_path) == ['world: zones the game would refuse or choke on: 0; left out and no place of FireRed\'s: 1 (closed)']


def test_each_fault_is_named_by_its_zone(tmp_path):
    put(tmp_path, 'blocked', ['.#'], layer={}, doors=[door((1, 0), 'home')])
    put(tmp_path, 'home', ['..'], layer={}, doors=[door((0, 0), 'nowhere'), door((1, 0), 'blocked', (5, 0))])
    put(tmp_path, 'none', ['##'], layer={})
    put(tmp_path, 'shut', ['##'], layer={}, shut=[[0, 0]])
    put(tmp_path, 'odd', ['.?'], layer={})
    assert said_of(tmp_path) == ['world: zones the game would refuse or choke on: 5 (blocked: 1 door cell blocked; home: 1 door to no zone, 1 door arriving past; '
                                 'none: left out, no cell of it is walked; odd: left out, no cell is written so; shut: its start is not walkable, no walked cell)']
