"""Fuchsia's tan strips on the ledge samples: a ledge's holed samples were never laid from the model, so the game's own ground (lawn or soil, no paving) showed
in the middle of a paved street. Made-up map."""
import import_letsgo_field as ilf
import terrain

RES = 4


def test_a_ledge_sample_the_model_paves_is_laid_and_every_other_stays_the_games(monkeypatch):
    fm = dict(id='made_up', tiles=['...', 'LLL', '...'], cells=[0] * 9, behaviors=[0, 0, 0, 0x3B, 0x3B, 0x3B, 0, 0, 0])
    paved = {(i, j) for j in range(RES, 2 * RES) for i in range(RES)}      # the west ledge cell alone
    monkeypatch.setattr(terrain, 'water_mask', lambda *a, **k: [[False] * (3 * RES) for _ in range(3 * RES)])
    monkeypatch.setattr(terrain, 'rim_blockers', lambda *a, **k: set(paved))
    mark = [[True] * (3 * RES) for _ in range(3 * RES)]
    md = dict(rec=dict(m=None), root=(0.0, 0.0, 1.0), cave=False)
    never = ilf.hole_never(md, fm, 3, 3, RES, mark, {(0, RES)}, lay=True)
    assert (1, RES) not in never and (0, RES) in never, 'paving is laid; a walk hole stays one'
    assert (RES, RES) in never, 'a ledge with no paving under it is the game\'s'
    assert (1, RES) in ilf.hole_never(md, fm, 3, 3, RES, mark, set()), 'no rim over a ledge, paved or not'
