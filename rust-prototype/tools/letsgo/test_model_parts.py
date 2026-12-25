"""Which parts of a model are drawn where (reports/model-parts-census): a part follows Let's Go's standing clip of the place it is
drawn in, and a mouth rests on the frame its standing clip holds."""
import char2glb


def test_a_part_hidden_only_in_the_field_is_marked_for_the_field():
    # Pidgey's folded wings: the battle wait shows them, the field wait hides them
    assert char2glb.part_extras('LWingCloseSkin', hidden=set(), worn_off=set(), field={'LWingCloseSkin': False}, battle=None) \
        == {'lg_hidden_field': True}
    assert char2glb.part_extras('BodySkin', set(), set(), {'LWingCloseSkin': False}, None) == {}


def test_a_part_the_default_hides_and_the_field_shows():
    assert char2glb.part_extras('coolerBoxSkin', {'coolerBoxSkin'}, set(), {}, None) == {'lg_hidden': True, 'lg_hidden_field': False}


def test_a_persons_battle_wait_is_its_own():
    # the juggler's balls: gone while he stands in the field, two of them in his hands in a battle
    assert char2glb.part_extras('ballASkin', {'ballASkin'}, set(), None, {'ballCSkin': False}) == {'lg_hidden': True, 'lg_hidden_battle': False}
    assert char2glb.part_extras('ballCSkin', {'ballCSkin'}, set(), None, {'ballCSkin': False}) == {'lg_hidden': True}


def test_a_part_not_worn_is_hidden_everywhere():
    assert char2glb.part_extras('hair01Skin', {'hair01Skin'}, {'hair01Skin'}, {}, {}) == {'lg_hidden': True}


def test_a_mouth_rests_where_the_standing_clip_holds_it():
    mats = [dict(name='Mouth', values=dict(ColorUVTranslateU=1.0, ColorUVTranslateV=0.0)),
            dict(name='Eye', values=dict(ColorUVTranslateU=1.0, ColorUVTranslateV=0.0)),
            dict(name='Body', values=dict(ColorUVTranslateV=0.0))]
    changed = char2glb.rest_as_standing(mats, {'Mouth': {'ColorUVTranslateV': 0.5}, 'Body': {'ColorUVTranslateV': 0.5}})
    assert changed == [('Mouth', 'ColorUVTranslateV', 0.0, 0.5)]
    assert mats[0]['values']['ColorUVTranslateV'] == 0.5 and mats[1]['values']['ColorUVTranslateV'] == 0.0
    assert mats[2]['values']['ColorUVTranslateV'] == 0.0, 'only eyes and mouths'
