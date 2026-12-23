"""A place taken from its record is the place a fresh make writes: every file of the world byte for byte, for each kind of place. The reader
and the layers write the zone files anew at every run, so what only the maker puts in them has to come back from the record."""
import json

import make_zone
from world import sinnoh_dress
from world.test_make_zone import folder, made_up


def zones():
    """A room wider than its floor (black beyond), a town with water and a placed thing, and a cave Let's Go lacks with a second layout."""
    spot = dict(id='town:object:0', kind='object', cell=[1, 1], at=[1.5, 0, 1.5], model='sign')
    return dict(room=dict(zone='room', kind='room', origin=[0, 0], width=40, height=4, cells=['.' * 40] * 4, source=dict(pack='made/room')),
                town=dict(zone='town', kind='town', origin=[0, 0], width=4, height=4, cells=['....', '.~~.', '.~~.', '....'], spots=[spot],
                          heights=[[0] * 4] * 4, source=dict(pack='made/town')),
                cave=dict(zone='cave', kind='cave', origin=[0, 0], width=3, height=3, cells=['###', '#.#', '###'], heights=[[0] * 3] * 3,
                          forms=dict(knockout=dict(cells=['###', '..#', '###']))))


def files(world):
    return {p.relative_to(world).as_posix(): p.read_bytes() for p in sorted(world.rglob('*')) if p.is_file() and '.made' not in p.parts}


def test_a_place_taken_from_its_record_is_the_place_a_fresh_make_writes(tmp_path, monkeypatch):
    model, settings, _ = made_up()
    tex = folder(tmp_path / 'tex', brick=(1, 2, 3, 255))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, settings, tex))
    monkeypatch.setattr(make_zone, 'read_placed', lambda romfs, work: (lambda name: (model, settings), tex))
    monkeypatch.setattr(make_zone, 'kind_dress', lambda *a: None)      # no Let's Go room to wear: the dress by rule
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    world = tmp_path / 'world'
    (world / 'zones').mkdir(parents=True)

    def run():
        for name, zone in zones().items():      # the reader
            (world / 'zones' / (name + '.json')).write_text(json.dumps(zone))
        made = make_zone.make_world('no romfs', str(world), str(tmp_path), log=lambda line: None)
        for name in zones():      # the Sinnoh dress's lists
            if (world / 'models' / (name + '.json')).is_file():
                sinnoh_dress.undressed(str(world), name)
        return sorted(made), files(world)

    made, fresh = run()
    assert made == ['cave', 'room', 'town']
    listed = json.loads(fresh['models/town.json'])
    assert listed['pieces'], 'the town has something to carry'
    assert any(' ' in row for row in json.loads(fresh['zones/room.json'])['cells'])
    made, again = run()
    assert made == []
    assert sorted(again) == sorted(fresh)
    assert [name for name in fresh if again[name] != fresh[name]] == []
