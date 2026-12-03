"""BL-3275: the flame of Charmander's tail and the like, baked from Let's Go's flame pictures (char2glb.flame_pixels). Pure numpy: no Let's Go
file is needed."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np

import char2glb


def test_a_flame_is_never_clear_and_fades_toward_its_tip():
    """BL-3275: the baked flame picture has no hole through it (the noise alone left black patches that looked like a missing picture),
    is clearer toward the tip (the top row) than at the base, and the tongues take the inner colour."""
    h, w = 64, 32
    rng = np.random.default_rng(3)
    streak = (rng.random((h, w)) > 0.7).astype(np.float32)            # patches of nothing at all in the noise
    fade = np.linspace(0.0, 1.0, h, dtype=np.float32)[:, None] * np.ones((1, w), dtype=np.float32)   # 0 at the tip, 1 at the base
    outer, inner = (1.0, 0.05, 0.0), (0.9, 0.6, 0.0)
    rgb, alpha = char2glb.flame_pixels(streak, fade, outer, inner)
    assert alpha.shape == (h, w) and rgb.shape == (h, w, 3)
    assert alpha.min() >= 0.2, 'no part of the flame is clear'
    assert alpha[:8].mean() < alpha[-8:].mean(), 'the tip is clearer than the base'
    assert alpha.max() <= 1.0 and rgb.min() >= 0.0 and rgb.max() <= 1.0
    tongue, gap = rgb[-1][streak[-1] > 0.5], rgb[-1][streak[-1] < 0.5]
    assert tongue[:, 1].mean() > gap[:, 1].mean(), 'a tongue is nearer the inner colour than the gaps'
    # Without the vertical picture (a flame whose material lacks one) the flame is whole too.
    _, flat = char2glb.flame_pixels(streak, np.ones((h, w), dtype=np.float32), outer, inner)
    assert flat.min() >= 0.5


if __name__ == '__main__':
    test_a_flame_is_never_clear_and_fades_toward_its_tip()
    print('ok')
