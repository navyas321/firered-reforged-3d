"""Tests for modern_moves_count.py on small tables in Showdown's own layout (one tab per level)."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import modern_moves_count as m

MOVES = """export const Moves = {
\tplainhit: {
\t\tnum: 401,
\t\taccuracy: 90,
\t\tbasePower: 90,
\t\tcategory: "Physical",
\t\tname: "Plain Hit",
\t\tpp: 10,
\t\tpriority: 0,
\t\tflags: { contact: 1, protect: 1, mirror: 1 },
\t\tsecondary: null,
\t\ttarget: "normal",
\t\ttype: "Water",
\t},
\tspeeddown: {
\t\tnum: 523,
\t\taccuracy: 100,
\t\tbasePower: 60,
\t\tcategory: "Physical",
\t\tname: "Speed Down",
\t\tpp: 20,
\t\tpriority: 0,
\t\tflags: { protect: 1, mirror: 1 },
\t\tsecondary: {
\t\t\tchance: 100,
\t\t\tboosts: {
\t\t\t\tspe: -1,
\t\t\t},
\t\t},
\t\ttarget: "allAdjacent",
\t\ttype: "Ground",
\t},
\tpunchy: {
\t\tnum: 409,
\t\tbasePower: 75,
\t\tcategory: "Physical",
\t\tname: "Punchy",
\t\tpp: 10,
\t\tpriority: 0,
\t\tflags: { contact: 1, protect: 1, punch: 1 },
\t\tdrain: [1, 2],
\t\ttype: "Fighting",
\t},
\tcoded: {
\t\tnum: 542,
\t\tbasePower: 110,
\t\tcategory: "Special",
\t\tname: "Coded",
\t\tpp: 10,
\t\tpriority: 0,
\t\tflags: { protect: 1 },
\t\tonModifyMove(move, pokemon, target) {
\t\t\tmove.accuracy = true;
\t\t},
\t\ttype: "Flying",
\t},
\temptything: {},
};
"""


def test_entries_reads_every_entry_including_empty_ones():
    e = m.entries(MOVES)
    assert set(e) == {"plainhit", "speeddown", "punchy", "coded", "emptything"}
    assert e["emptything"] == ""


def test_shapes():
    e = m.entries(MOVES)
    assert m.shape(e["plainhit"]) == ("plain hit", [])
    kind, extras = m.shape(e["speeddown"])
    assert kind == "simple extras" and extras[0][0] == "secondary" and "spe: -1" in extras[0][1]
    kind, extras = m.shape(e["punchy"])
    assert kind == "simple extras" and ("flags+", "punch") in extras and extras[0][0] == "drain"
    assert m.shape(e["coded"])[0] == "code"


def test_signature_ignores_power_and_new_flags_but_not_the_effect():
    e = m.entries(MOVES)
    other = e["speeddown"].replace("basePower: 60", "basePower: 75").replace("mirror: 1 }", "mirror: 1, bullet: 1 }")
    assert m.signature(other) == m.signature(e["speeddown"])
    assert m.signature(e["speeddown"].replace("spe: -1", "spe: -2")) != m.signature(e["speeddown"])
    assert m.signature(e["coded"]) is None


def test_learned_takes_only_the_kind_range():
    table = "export const Learnsets = {\n\tbulbasaur: {\n\t\tlearnset: {\n\t\t\tleafage: [\"7L1\"],\n\t\t},\n\t},\n" \
            "\tchikorita: {\n\t\tlearnset: {\n\t\t\tmagicalleaf: [\"8L1\"],\n\t\t},\n\t},\n};\n"
    nums = {"bulbasaur": 1, "chikorita": 152}
    assert dict(m.learned(table, 1, 151, nums)) == {"leafage": {"bulbasaur"}}
    assert dict(m.learned(table, 152, 386, nums)) == {"magicalleaf": {"chikorita"}}


def test_another_showdown_commit_is_refused(tmp_path, monkeypatch):
    # D-231: only the pinned commit counts. A checkout elsewhere is refused before anything is read or written,
    # unless --any-commit says it is exploration.
    out = tmp_path / "report.md"
    monkeypatch.setattr(m, "showdown_commit", lambda path: "0123456789abcdef")
    assert m.main(["--showdown", str(tmp_path), "--out", str(out)]) == 2
    assert not out.exists()
    monkeypatch.setattr(m, "showdown_commit", lambda path: "")
    assert m.main(["--showdown", str(tmp_path), "--out", str(out)]) == 2


def test_the_paths_are_required():
    import pytest
    with pytest.raises(SystemExit):
        m.main(["--out", "x.md"])
    with pytest.raises(SystemExit):
        m.main(["--showdown", "ps"])


if __name__ == "__main__":
    for name, f in list(globals().items()):
        if name.startswith("test_"):
            f()
    print("ok")
