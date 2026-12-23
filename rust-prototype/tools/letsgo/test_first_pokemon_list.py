"""setup order design, piece 10: the Pokemon are made beside the people; only the list they both write waits for the people.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_first_pokemon_list.py"""
import os
import sys
import tempfile
import threading

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_all  # noqa: E402
import import_letsgo_pokemon  # noqa: E402


def test_the_pokemon_stage_begins_while_the_people_are_made_and_is_told_when_their_list_is_written(tmp_path):
    began, seen = threading.Event(), {}

    def runner(script, *args, started=None, env=None):
        if script == 'import_letsgo_trainers.py':
            seen['beside'] = began.wait(5)
        else:
            seen['mark'] = env[import_all.PEOPLE_DONE_ENV]
            seen['early'] = os.path.exists(seen['mark'])
            began.set()
            for _ in range(500):
                if os.path.exists(seen['mark']):
                    seen['told'] = True
                    return
                threading.Event().wait(0.01)
    stages = ['import_letsgo_trainers.py', 'import_letsgo_pokemon.py']
    import_all.run_together(stages, {s: [] for s in stages}, runner, str(tmp_path / 'released.done'))
    assert seen == {'beside': True, 'mark': seen['mark'], 'early': False, 'told': True}


def test_alone_the_pokemon_wait_for_nothing(monkeypatch):
    monkeypatch.delenv('FR3D_IMPORT_PEOPLE_DONE', raising=False)
    import_letsgo_pokemon.people_written()


def test_the_list_is_written_only_after_the_people_s(monkeypatch, tmp_path):
    done = str(tmp_path / 'done')
    monkeypatch.setenv('FR3D_IMPORT_PEOPLE_DONE', done)
    waiting = threading.Thread(target=import_letsgo_pokemon.people_written, daemon=True)
    waiting.start()
    waiting.join(1.2)
    assert waiting.is_alive()
    open(done, 'w').close()
    waiting.join(5)
    assert not waiting.is_alive()
