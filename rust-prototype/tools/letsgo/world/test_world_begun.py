"""BUG-5e1a7c95: a place that never ends could not be named: a run's log said a place when it was made, and nothing when it was
begun, so the one that hung (five_island) was found with a profiler. Each place is said as its making begins, by the worker itself."""
import json
import os
import re

import make_zone


def test_each_place_is_said_as_its_making_begins(tmp_path, monkeypatch, capsys):
    def read_source(romfs, source, work):
        return {}, {}, str(tmp_path)      # nothing to make: the begin line is what is asked
    monkeypatch.setattr(make_zone, 'read_source', read_source)
    (tmp_path / 'zones').mkdir()
    for name in ('z1', 'z2'):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], width=4, height=4, source=dict(pack='made/' + name))))
    make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=lambda line: None)
    said = capsys.readouterr().out
    for name in ('z1', 'z2'):
        assert re.search(r'^world: %s begun \d\d:\d\d:\d\d \(process %d\)$' % (name, os.getpid()), said, re.M), said
