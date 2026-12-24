"""The one command for the game's loader: the zones read when they are not there, the layers written beside them."""
import json

import lay
from test_plan import firered, made_zone, put


def test_it_reads_the_zones_when_none_are_there_and_writes_their_layers(tmp_path):
    out, data, rows = tmp_path / "world", tmp_path / "data", tmp_path / "rows"
    for zone, name, come in (("made001", "made_town", "made_house"), ("made002", "made_house", "made_town")):
        put(rows / (zone + ".json"), {"zone": zone, "firered": name, "from": come, "rows": []})
    put(data / "world.json", {"maps": [firered("made_town", "made_house"), firered("made_house", "made_town")]})
    put(data / "field.json", {"bytes": [], "labels": {}, "handlers": []})
    asked = []

    def read(folder):
        asked.append(folder)
        put(out / "index.json", {})
        put(out / "zones" / "made001.json", made_zone("made001", "made002", [2, 2]))
        put(out / "zones" / "made002.json", made_zone("made002", "made001", [2, 2]))

    said = lay.lay(str(out), str(data), read, str(rows))
    assert asked == [str(out)] and "hand rows: 0" in said
    assert json.loads((out / "layers" / "made001.json").read_text(encoding="utf-8"))["firered"] == "made_town"
    lay.lay(str(out), str(data), read, str(rows))
    assert len(asked) == 1, "zones that are there are not read again"
