"""stop-named-not-fatal: import_all.py lets a stage that ends with exit code 3 (maps stopped, named in its STOPPED MAP lines) finish the run: the other stages run,
and the run ends with exit code 3 after the last one. Any other failing code still stops the run. Made-up stage scripts in a temp folder."""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_all  # noqa: E402


def stage_folder(codes):
    here = tempfile.mkdtemp()
    for name, code in codes.items():
        open(os.path.join(here, name), 'w').write('import sys; print("ran %s"); sys.exit(%d)' % (name, code))
    return here


def test_a_stage_that_ends_with_3_does_not_stop_the_run_and_is_remembered():
    import_all.HERE = stage_folder({'a.py': 3, 'b.py': 0})
    import_all.STOPPED_STAGES.clear()
    import_all.run('a.py', env=dict(os.environ))
    import_all.run('b.py', env=dict(os.environ))      # the next stage runs
    assert import_all.STOPPED_STAGES == ['a.py']


def test_any_other_failing_code_still_stops_the_run():
    import_all.HERE = stage_folder({'a.py': 1})
    import_all.STOPPED_STAGES.clear()
    try:
        import_all.run('a.py', env=dict(os.environ))
    except Exception as e:  # noqa: BLE001
        assert getattr(e, 'returncode', None) == 1
    else:
        raise AssertionError('exit 1 must stop')
    assert import_all.STOPPED_STAGES == []
