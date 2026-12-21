"""Whether a Brilliant Diamond Pokemon roams with its field idle: Let's Go's rule (import_letsgo_pokemon.field_idle_choice, D-36) read
from the made model instead of the converter's numbers.

The game plays the FieldIdle clip of a roaming, following or sheet-field Pokemon only for an entry with `field_idle: true`
(src/models.rs). Let's Go's importer sets it when the field idle stands closer to the walk than the battle idle does (a flier that hovers in
it); Brilliant Diamond's entries never had it, so its fliers roamed on the battle idle. The distance is the model's usual lowest point
(median over the clip of each moment's lowest vertex, floor_check.Model.clip_lows) in each clip: the same unit for all three, so the
rule needs no size. A model without a FieldIdle clip has no choice to make (None).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))


def field_idle_of(glb_path):
    """True: roam on the FieldIdle clip; False: on the Idle clip; None: the model has no FieldIdle clip (or no Idle / Walk to compare with)."""
    import floor_check
    m = floor_check.Model(glb_path)
    if not all(c in m.anims for c in ('FieldIdle', 'Idle', 'Walk')):
        return None
    walk, _ = m.clip_lows('Walk')
    field, _ = m.clip_lows('FieldIdle')
    battle, _ = m.clip_lows('Idle')
    return abs(field - walk) <= abs(battle - walk)
