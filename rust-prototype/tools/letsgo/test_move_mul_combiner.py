"""AURA SPHERE's and FOCUS BLAST's glows ask for the combiner that multiplies the first picture: drawn as that."""
from moves import bd_particles as B

WORDS = {'_keywords': ['_COMBINER_ALPHABLEND_MUL_TEX0']}


def held(e, floats=WORDS):
    unread = {'combiner alphablend_mul_tex0'}
    B.mul_bd(e, floats, unread)
    return bool(unread)


def test_one_picture_laid_by_alpha_is_drawn():
    assert not held({'blend': 'over'})


def test_another_blend_or_a_further_picture_is_held():
    assert held({'blend': 'add'}) and held({'blend': 'over', 'second': {'file': 'x'}})
