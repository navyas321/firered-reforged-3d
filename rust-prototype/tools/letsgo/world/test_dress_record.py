"""A place the Sinnoh dress dresses is still the finished place of its record: the next run does not make it again."""
import json

import goes_on
from world import sinnoh_dress


def test_a_dressed_place_s_record_holds_its_dressed_list(tmp_path):
    """The dress rewrites models/<zone>.json after the maker recorded it, so every run made each of the dressed places again."""
    (tmp_path / 'models').mkdir()
    for name in ('cave.json', 'cave@two.json'):
        (tmp_path / 'models' / name).write_text(json.dumps(dict(pieces=[dict(model='pieces/a.glb', dress=True), dict(model='pieces/b.glb')])))
    goes_on.record_model(str(tmp_path), 'cave', 'held', {'models/cave.json', 'models/cave@two.json'})
    assert goes_on.read_model(str(tmp_path), 'cave')
    sinnoh_dress.undressed(str(tmp_path), 'cave')
    assert goes_on.read_model(str(tmp_path), 'cave') == ('held', {'models/cave.json', 'models/cave@two.json'})
    sinnoh_dress.undressed(str(tmp_path), 'cave')      # the next run's dress starts from the kept list: the same again
    assert goes_on.read_model(str(tmp_path), 'cave')
    sinnoh_dress.undressed(str(tmp_path), 'bare')      # no record, no list: nothing is written
    assert not (tmp_path / '.made' / 'bare.json').exists()
