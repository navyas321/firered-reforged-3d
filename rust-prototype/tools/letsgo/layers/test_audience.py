"""The people in a gym's stands (audience.py)."""
import json

import audience


def test_every_seated_person_nobody_of_fire_red_s_was_laid_on_sits_in_the_stands_and_jessie_s_seat_stays_empty(tmp_path):
    seat = lambda n, model, pose="chairwait01": {"id": "z:person:%d" % n, "kind": "person", "cell": [n, 0], "at": [n, 1.6, 0], "facing": "east", "pose": pose, "model": model}
    zone = {"zone": "z", "spots": [seat(0, "tr0027_02_shortpants"), seat(1, "tr0028_02_miniskirt"), seat(2, "tr0016_00_musashi"),
                                   seat(3, "tr0065_00_oldf", pose="speak01"), {"id": "z:person:4", "kind": "person", "cell": [4, 0], "pose": "chairwait01"}]}
    for folder, data in (("zones", zone), ("layers", {"zone": "z", "spots": {"npc:1": "z:person:1"}})):
        (tmp_path / folder).mkdir()
        (tmp_path / folder / "zpc01.json").write_text(json.dumps(data))      # a Center's benches are no stands
        (tmp_path / folder / "zgym01.json").write_text(json.dumps(data))
    assert audience.lay(str(tmp_path)) == ["zgym01: 1 in the stands"]
    got = json.loads((tmp_path / "layers" / "zgym01.json").read_text())["audience"]
    assert got == [{"spot": "z:person:0", "cell": [0, 0], "at": [0, 1.6, 0], "facing": "east", "model": "tr0027_02_shortpants"}]
