"""A room's layer says who it draws and the cells he is asked from (D-2123)."""
import asked


def test_a_person_is_asked_from_beside_and_a_trainer_from_his_sight_too():
    walked = {(x, z) for x in range(8) for z in range(4)} - {(2, 2)}
    place = {'npcs': [{'graphics': 'OBJ_EVENT_GFX_ROCKET_M', 'movement': 'MOVEMENT_TYPE_FACE_RIGHT', 'trainer_sight': '3'},
                      {'graphics': 'OBJ_EVENT_GFX_ITEM_BALL', 'movement': 'MOVEMENT_TYPE_NONE'},
                      {'graphics': 'OBJ_EVENT_GFX_CLIPBOARD', 'movement': 'MOVEMENT_TYPE_INVISIBLE'}]}
    layer = {'cells': {'npc:1': [2, 1], 'npc:2': [5, 1], 'npc:3': [6, 1]}}
    assert asked.bodies(place, layer, walked) == [{'cell': [2, 1], 'kind': 'person', 'ask': [[2, 0], [1, 1], [3, 1], [4, 1], [5, 1]]}]
