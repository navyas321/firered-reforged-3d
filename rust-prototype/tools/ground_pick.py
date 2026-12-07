"""Which metatile is a map's source-art ground (import_art): the one the player mostly walks on that has a picture."""
import collections


def counter(cells, behaviors, drawn):
    """The metatile counts to take the ground from. `cells` are the map's cell words (metatile in the low 10 bits, collision in bits 10-11),
    `behaviors` each cell's behaviour, `drawn` which metatiles have anything drawn. A metatile with nothing drawn (the Pokemon Tower's void)
    is never the ground, and a map whose floor cells all carry a behaviour (the Tower's) still gets the tile it walks on."""
    tiers = (
        lambda i, v: not (v >> 10) & 3 and behaviors[i] == 0 and drawn[v & 1023],
        lambda i, v: not (v >> 10) & 3 and drawn[v & 1023],
        lambda i, v: drawn[v & 1023],
        lambda i, v: True,
    )
    for keep in tiers:
        c = collections.Counter(v & 1023 for i, v in enumerate(cells) if keep(i, v))
        if c:
            return c
    return collections.Counter()
