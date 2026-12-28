"""A film set's Brilliant Diamond models are hard links of an older set's: `--moves --behind=<set>` makes the Pokemon too once a model row was
added since they were made (the 279 models of 12-25 stood in every set after row bd-mouth-at-a-cry)."""
import bdsp_import


def rows_in(folder, *names):
    folder.mkdir(exist_ok=True)
    for n in names:
        (folder / (n + '.json')).write_text('{}')
    return str(folder)


def test_moves_alone_stays_moves_alone_until_a_model_row_is_added(tmp_path):
    rows = rows_in(tmp_path / 'rows', 'bd-blink', 'moves-alpha-colour', '_group')
    made = tmp_path / 'set'
    behind = ['--moves', '--behind=' + str(made)]
    assert bdsp_import.moves_only(['--moves'], rows) and not bdsp_import.moves_only([], rows)
    assert not bdsp_import.moves_only(behind, rows), 'a set that says nothing of its rows is behind'
    bdsp_import.note_rows(str(made / 'models'), rows)
    assert bdsp_import.moves_only(behind, rows)
    rows_in(tmp_path / 'rows', 'moves-camera-look-at')
    assert bdsp_import.moves_only(behind, rows), 'a move row asks for no model'
    rows_in(tmp_path / 'rows', 'bd-mouth-at-a-cry')
    assert not bdsp_import.moves_only(behind, rows)


def test_a_setup_without_the_recipes_notes_nothing(tmp_path):
    bdsp_import.note_rows(str(tmp_path / 'models'), str(tmp_path / 'absent'))
    assert not (tmp_path / 'models').exists()
