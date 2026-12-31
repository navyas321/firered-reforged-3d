"""Let's Go's walking dust is made with the world's effects (card field-walk-dust-made): the puff under a walker's feet, for the
dock truck's wheels. Read from the player's own files, soft as they give it."""
import json
import os

import pytest

from world import made_effects

NAME = 'ef_chara_walk_soil_smoke'


def test_the_walking_dust_is_a_scenes_effect(tmp_path):
    (tmp_path / 'zones').mkdir()
    assert NAME in made_effects.all_effects(str(tmp_path)), 'the walking dust is not made'


def test_the_made_set_holds_the_dust_with_the_files_own_soft_picture(tmp_path):
    romfs = os.environ.get('FIRERED_LG_ROMFS', '')
    if not os.path.isfile(os.path.join(romfs, *made_effects.PARTICLES.split('/'), 'chara_walk_soil', NAME + '.ptcl')):
        pytest.skip("needs Let's Go's own files")
    (tmp_path / 'zones').mkdir()
    world = str(tmp_path)
    made_effects.make(romfs, world, log=lambda line: None)
    with open(os.path.join(world, 'effects.json'), encoding='utf-8') as f:
        table = json.load(f)
    assert NAME in table['effects'] and NAME not in table['not_made']
    for emitter in table['effects'][NAME]['emitters']:
        picture = emitter['picture']
        assert os.path.isfile(os.path.join(world, 'effects', picture['file'])) or os.path.isfile(os.path.join(world, picture['file'])), picture
        assert picture['across'] * picture['down'] > 1 and picture['frames'] > 1, "Let's Go's own sheet of smoke, no plain disc"
        assert emitter['blend'] == 'over' and emitter['soft'] > 0, 'soft against the ground, as the file has it'
