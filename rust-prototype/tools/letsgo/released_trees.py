"""relfit (BUG-c7f94c15): the trees of a released map (Pallet Town, Route 1: files kept byte for byte from the released importer) get the same low-crown
cut as every other map's: the crown triangles that hang below head height over a cell one walks on are taken out of the file's index buffers. Nothing else of
the file changes. Pure bytes in, bytes out; the importer step that decides WHICH triangles is `released_tree_cut` in import_letsgo_field."""
import json
import struct


def released_ids(maps):
    """The maps whose files the released importer made and this importer keeps byte for byte: the rule's list for the Setup row."""
    return []      # STUB


def cut_triangles(glb, doomed):
    """`glb` (bytes of a binary glTF) with every triangle of a FieldTreeShader04/05/02 material's primitive removed for which `doomed(((x, y, z) x3))` is true.
    Returns the new bytes; `glb` itself when nothing is cut."""
    return glb      # STUB
