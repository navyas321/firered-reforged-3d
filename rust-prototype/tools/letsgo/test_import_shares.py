"""temp-leftovers: the folder of the stages' memory claims goes when the run ends, also when a stage fails.
usage: python -m pytest -q test_import_shares.py"""
import os

import pytest

import import_all


@pytest.mark.parametrize('fails', [False, True])
def test_the_claims_folder_is_gone_after_the_run(monkeypatch, tmp_path, fails):
    monkeypatch.delenv('FR3D_IMPORT_CLAIMS', raising=False)
    monkeypatch.setattr(import_all.par, 'free_memory', lambda: 8 << 30)
    seen = []

    def runner(script, *args, started=None, env=None):
        seen.append(env['FR3D_IMPORT_CLAIMS'])
        assert os.path.isdir(seen[-1])
        if fails:
            raise RuntimeError('a stage that fails')

    script = 'import_letsgo_battle.py'
    if fails:
        with pytest.raises(RuntimeError):
            import_all.run_together([script], {script: []}, runner=runner, mark=str(tmp_path / 'mark'))
    else:
        import_all.run_together([script], {script: []}, runner=runner, mark=str(tmp_path / 'mark'))
    assert seen and not os.path.exists(seen[0])
