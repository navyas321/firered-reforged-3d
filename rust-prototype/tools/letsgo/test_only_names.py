"""The names of --only, as a list file written on Windows gives them: a line end stays on the last one, and the run asked for no such zone."""
import import_letsgo_world


def test_a_name_with_a_line_end_on_it_is_that_name():
    *_, only = import_letsgo_world.arguments(['romfs', 'out', '--only', 'town001, water_path\r\n'])
    assert only == ['town001', 'water_path']


def test_a_list_of_nothing_but_line_ends_is_refused():
    import pytest
    with pytest.raises(SystemExit):
        import_letsgo_world.arguments(['romfs', 'out', '--only', '\r\n'])
