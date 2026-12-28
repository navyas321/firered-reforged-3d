"""EARTHQUAKE's `pri_guid`, the plain red floor its makers built the cracks by, is not drawn."""
from moves import lg_particles


def test_a_guide_is_not_an_emitter_of_the_effect():
    assert lg_particles.guide('pri_guid')
    assert not any(map(lg_particles.guide, ['kem', 'stone', 'stone_Child', 'kem_up_02']))
