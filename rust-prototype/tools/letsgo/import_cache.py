"""A cache of the import's results that are a pure function of the game's files and the importer's code, kept OUTSIDE the made assets.

Used only when FR3D_LETSGO_CACHE names a folder (the developers' trial imports set it). Setup does not set it: a player's first install (and every
later one) runs exactly as before, with no cache read and none written. Each entry is named by a key, the sha256 of everything its result reads:
the functions that compute it (import_cache.DOOR_TABLE_FUNCTIONS, RELEASED_FUNCTIONS), the game's model files (name, size and time of each file of the field archive, and the zone names file), and the entry's own
inputs. A changed key is another name: it recomputes, never reuses. An entry is written whole (a temporary name, then renamed).
"""
import hashlib
import json
import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__))
ENV = 'FR3D_LETSGO_CACHE'
ZONE_NAMES = os.path.join('bin', 'field', 'param', 'placement', 'table', 'ZoneNameHashTable.tbl')


def folder():
    """The cache folder, or None: no cache (Setup, and every run that does not ask for one)."""
    path = os.environ.get(ENV)
    if not path:
        return None
    os.makedirs(path, exist_ok=True)
    return path


# What each cached step's key reads of the importer's code (BUG cache-keys). The key used to hash every importer file, so each branch was another key
# and the caches never hit. Now an entry is keyed on (a) its real inputs (the game's files, the data files named below), (b) the SOURCE TEXT of the
# functions listed here, which are the ones its result is computed by (read from the call path: `step_reach.call_path`), and (c) a constant that a
# person bumps on doubt. Add a function to a list when the step starts to depend on it: test_import_cache_keys fails, naming it, when it does not.
# (a) What the step reads that is a file of this folder, besides the game's files:
DOOR_TABLE_DATA = ('letsgo_roots.json', 'letsgo_kinds.json')
RELEASED_DATA = ('letsgo_roots.json', 'letsgo_kinds.json')
# (c) Bump a version when you cannot tell whether a change reaches the step (dynamic code, a file the lists do not name, a changed pinned input):
DOOR_TABLE_CACHE_VERSION = 1
RELEASED_CACHE_VERSION = 6      # 5: the released maps tree cut decides on the file own triangles (1.3.1). 2: released_tree_cut cut nothing (c7f94c15); a result cached before is made again. 3: the door panels' leaves and their motion files; 4: a room machine's glass is written blend (G18)
# (b) The door table: import_letsgo_field.door_table and plan, and what they call.
DOOR_TABLE_FUNCTIONS = (
    ('import_letsgo_field', 'walls_kind'),
    # pictures written whole and renamed (door pictures once per run, 12-21)
    ('import_letsgo_field', 'table_model_keys'),
    ('bntx', 'put_whole'),
    # area_rules
    ('area_rules', 'model_parts'),
    ('area_rules', '_tri_arrays'),
    ('area_rules', '_tri_centres'),
    ('area_rules', 'object_of'),
    ('area_rules', 'part_kind'),
    ('area_rules', 'prop_fills'),
    ('area_rules', 'mark_raised'),
    ('area_rules', 'raised_strips'),
    ('area_rules', 'top_of'),
    # bntx
    ('bntx', 'deswizzle'),
    ('bntx', 'div_up'),
    ('bntx', 'export'),
    ('bntx', 'name_at'),
    ('bntx', 'rgb565'),
    ('bntx', 'rgb5a1'),
    ('bntx', 'textures'),
    ('bntx', 'to_image'),
    # gf2glb
    ('gf2glb', '_columns'),
    ('gf2glb', '_keep'),
    ('gf2glb', '_prefetch_pool'),
    ('gf2glb', 'crown_owners'),
    ('gf2glb', 'decode_column'),
    ('gf2glb', 'decode_vertices'),
    ('gf2glb', 'kept_owners'),
    ('gf2glb', 'owners_name'),
    ('gf2glb', 'prefetch_owners'),
    ('gf2glb', 'standing_tris'),
    ('gf2glb', 'tree_ids'),
    ('gf2glb', 'whole_standing'),
    # gfbmdl
    ('gfbmdl', 'T.__init__'),
    ('gfbmdl', 'T._ind'),
    ('gfbmdl', 'T._vec'),
    ('gfbmdl', 'T.bytes_'),
    ('gfbmdl', 'T.off'),
    ('gfbmdl', 'T.scalar'),
    ('gfbmdl', 'T.scalars'),
    ('gfbmdl', 'T.string'),
    ('gfbmdl', 'T.strings'),
    ('gfbmdl', 'T.struct_'),
    ('gfbmdl', 'T.table'),
    ('gfbmdl', 'T.tables'),
    ('gfbmdl', 'load'),
    # gfpak
    ('gfpak', 'read'),
    # import_letsgo_field
    ('import_letsgo_field', 'Models.aparts'),
    ('import_letsgo_field', 'Models.boxes'),
    ('import_letsgo_field', 'Models.door_kinds'),
    ('import_letsgo_field', 'Models.doors_of'),
    ('import_letsgo_field', 'Models.get'),
    ('import_letsgo_field', 'Models.load'),
    ('import_letsgo_field', 'Models.texdir'),
    ('import_letsgo_field', 'door_table'),
    ('import_letsgo_field', 'plan'),
    ('import_letsgo_field', 'wall_kind'),
    # lane_fit
    ('lane_fit', '_runs'),
    ('lane_fit', 'fit'),
    ('lane_fit', 'laid'),
    ('lane_fit', 'length_fit'),
    ('lane_fit', 'model_lines'),
    ('lane_fit', 'move'),
    ('lane_fit', 'rail_table'),
    ('lane_fit', 'row_of'),
    # scenery_kinds
    ('scenery_kinds', 'door_kind'),
    ('scenery_kinds', 'door_node'),
    ('scenery_kinds', 'is_building_sign'),
    ('scenery_kinds', 'is_door_node'),
    ('scenery_kinds', 'is_fence_node'),
    ('scenery_kinds', '_node_says'),
    ('scenery_kinds', 'is_foot_part'),
    ('scenery_kinds', 'is_sign_node'),
    ('scenery_kinds', 'is_statue_stone'),
    ('scenery_kinds', 'kind'),
    ('scenery_kinds', 'standing_piece'),
    ('scenery_kinds', 'table'),
    # step_clock
    ('step_clock', 'startup'),
    ('step_clock', 'tally'),
    # tree_crowns
    ('tree_crowns', 'Report.__init__'),
    ('tree_crowns', 'Report.note'),
    ('tree_crowns', '_Join.__init__'),
    ('tree_crowns', '_Join.find'),
    ('tree_crowns', '_Join.join'),
    ('tree_crowns', '_Mesh.__init__'),
    ('tree_crowns', '_Mesh.corners'),
    ('tree_crowns', '_Mesh.nearest'),
    ('tree_crowns', '_Mesh.pool'),
    ('tree_crowns', '_index_pattern'),
    ('tree_crowns', '_key_tris'),
    ('tree_crowns', '_nearest'),
    ('tree_crowns', '_onto'),
    ('tree_crowns', '_pair_trunk'),
    ('tree_crowns', '_same'),
    ('tree_crowns', '_split'),
    ('tree_crowns', '_trunks'),
    ('tree_crowns', '_unmatched'),
    ('tree_crowns', 'bound'),
    ('tree_crowns', 'fit'),
    ('tree_crowns', 'owners'),
    ('tree_crowns', 'trees'),
    ('tree_crowns', 'ulp'),
    ('tree_crowns', 'umeyama'),
    # world_fit
    ('world_fit', '_bbox'),
    ('world_fit', '_components'),
    ('world_fit', 'bone_path'),
    ('world_fit', 'doors'),
    ('world_fit', 'is_door'),
    ('world_fit', 'parts'),
)

# The released step: the pinned released importer (every file of tools/letsgo_released, hashed whole), then its rewrites in import_letsgo_field and mips.
RELEASED_FUNCTIONS = (
    # a sign's cell takes no tree and no fill (sign-cells)
    ('area_rules', 'sign_cells'),
    ('area_rules', 'signs_kept'),
    ('import_letsgo_field', 'walls_kind'),
    # the Pallet bank's end piece squared on copies (pallet-bank-end)
    ('bank_end', 'square_toe'),
    ('bank_end', 'square_glb'),
    ('bank_end', '_inverse'),
    ('import_letsgo_field', 'released_bank_end'),
    # pictures written whole and renamed; the parent's door folder; the numpy reader (speed-ups of 12-21)
    ('bntx', 'put_whole'),
    ('gf2glb', 'save_picture'),
    ('import_letsgo_field', 'door_pictures_dir'),
    ('world_fit', '_read_triangles'),
    ('glb_stage', 'key'),
    ('glb_stage', 'read'),
    ('glb_stage', 'staged'),
    ('glb_stage', 'put'),
    ('glb_stage', 'again'),
    # the released maps' tree cut (c7f94c15)
    ('area_rules', 'cell_of'),
    ('area_rules', 'low_crown_cut'),
    ('area_rules', '_vertex_groups'),
    ('area_rules', 'stacked'),
    ('area_rules', 'things'),
    ('area_rules', 'walkable'),
    ('area_rules', 'beyond_walked'),
    ('area_rules', 'beyond_cells'),
    ('area_rules', 'with_beyond'),
    ('import_letsgo_field', 'released_root'),
    ('import_letsgo_field', 'released_tree_cut'),
    ('import_letsgo_field', 'tree_cut_one'),
    ('import_letsgo_field', 'released_tree_doomed'),
    ('import_letsgo_field', 'released_tree_decide'),
    ('released_trees', 'cut_triangles'),
    ('released_trees', 'cut_by_primitive'),
    ('released_trees', 'released_ids'),
    ('world_fit', 'low_samples'),
    ('world_fit', 'low_samples_many'),
    # area_rules
    ('area_rules', 'model_parts'),
    ('area_rules', '_tri_arrays'),
    ('area_rules', '_tri_centres'),
    ('area_rules', 'object_of'),
    ('area_rules', 'part_kind'),
    ('area_rules', 'prop_fills'),
    ('area_rules', 'mark_raised'),
    ('area_rules', 'raised_strips'),
    ('area_rules', 'top_of'),
    # bntx
    ('bntx', 'deswizzle'),
    ('bntx', 'div_up'),
    ('bntx', 'export'),
    ('bntx', 'name_at'),
    ('bntx', 'rgb565'),
    ('bntx', 'rgb5a1'),
    ('bntx', 'textures'),
    ('bntx', 'to_image'),
    # cave_arrival
    ('cave_arrival', '_q'),
    ('cave_arrival', '_ref'),
    ('cave_arrival', '_tab'),
    ('cave_arrival', '_u32'),
    ('cave_arrival', '_vec'),
    # door_panels
    ('door_panels', '_at'),
    ('door_panels', '_yaw'),
    ('door_panels', 'check_rotation'),
    ('door_panels', 'door_sound'),
    ('door_panels', 'doorways'),
    ('door_panels', 'entry_door_sound'),
    ('door_panels', 'export_models'),
    ('door_panels', 'frame_raw'),
    ('door_panels', 'leaf_keys'),
    ('door_panels', 'instances'),
    ('door_panels', 'instances_of'),
    ('door_panels', 'model_file'),
    ('door_panels', 'motion'),
    ('door_panels', 'motion_file'),
    ('door_panels', 'pair'),
    ('door_panels', 'zone_models'),
    ('door_panels', 'zone_names'),
    ('door_panels', 'zone_of'),
    # game_data
    ('game_data', 'data_file'),
    # gf2glb
    ('gf2glb', 'GLB._pad'),
    ('gf2glb', 'GLB.image'),
    ('gf2glb', 'GLB.keep_used_textures'),
    ('gf2glb', 'GLB.save'),
    ('gf2glb', 'GLB.view'),
    ('gf2glb', '_columns'),
    ('gf2glb', '_keep'),
    ('gf2glb', '_prefetch_pool'),
    ('gf2glb', 'canopy_normals'),
    ('gf2glb', 'choose'),
    ('gf2glb', 'crown_owners'),
    ('gf2glb', 'decode_column'),
    ('gf2glb', 'decode_vertices'),
    ('gf2glb', 'kept_owners'),
    ('gf2glb', 'lg_extras'),
    ('gf2glb', 'lg_kind'),
    ('gf2glb', 'owners_name'),
    ('gf2glb', 'picture'),
    ('gf2glb', 'picture_kind'),
    ('gf2glb', 'prefetch_owners'),
    ('gf2glb', 'read_file'),
    ('gf2glb', 'standing_tris'),
    ('gf2glb', 'tex_name'),
    ('gf2glb', 'tree_ids'),
    ('gf2glb', 'tree_texture'),
    ('gf2glb', 'whole_standing'),
    # gfbanm (the door models' motion files)
    ('gfbanm', '_events'),
    ('gfbanm', '_rot_track'),
    ('gfbanm', '_union'),
    ('gfbanm', '_vec_track'),
    ('gfbanm', 'load'),
    ('gfbanm', 'packed_quat'),
    ('gfbanm', 'unpack_s15'),
    # gfbmdl
    ('gfbmdl', 'T.__init__'),
    ('gfbmdl', 'T._ind'),
    ('gfbmdl', 'T._vec'),
    ('gfbmdl', 'T.bytes_'),
    ('gfbmdl', 'T.off'),
    ('gfbmdl', 'T.scalar'),
    ('gfbmdl', 'T.scalars'),
    ('gfbmdl', 'T.string'),
    ('gfbmdl', 'T.strings'),
    ('gfbmdl', 'T.struct_'),
    ('gfbmdl', 'T.table'),
    ('gfbmdl', 'T.tables'),
    ('gfbmdl', 'load'),
    # gfpak
    ('gfpak', 'fnv1a64'),
    ('gfpak', 'read'),
    # glb_merge
    ('glb_merge', 'Out.__init__'),
    ('glb_merge', 'Out.save'),
    ('glb_merge', 'Out.view'),
    ('glb_merge', '_add'),
    ('glb_merge', '_extras'),
    ('glb_merge', 'accessor_values'),
    ('glb_merge', 'merge'),
    ('glb_merge', 'read'),
    # import_cache
    ('import_cache', 'entry_path'),
    # import_letsgo_field
    ('import_letsgo_field', 'Models.aparts'),
    ('import_letsgo_field', 'Models.door_instances'),
    ('import_letsgo_field', 'Models.door_instances_of_model'),
    ('import_letsgo_field', 'Models.door_kinds'),
    ('import_letsgo_field', 'Models.door_model'),
    ('import_letsgo_field', 'Models.door_zone'),
    ('import_letsgo_field', 'Models.get'),
    ('import_letsgo_field', 'Models.load'),
    ('import_letsgo_field', 'Models.texdir'),
    ('import_letsgo_field', 'add_door_panels'),
    ('import_letsgo_field', 'add_roof_heights'),
    ('import_letsgo_field', 'door_key'),
    ('import_letsgo_field', 'door_panel_entry'),
    ('import_letsgo_field', 'door_report_kept'),
    ('import_letsgo_field', 'door_step'),
    ('import_letsgo_field', 'keep_entries'),
    ('import_letsgo_field', 'released_cache_restore'),
    ('import_letsgo_field', 'released_cache_snapshot'),
    ('import_letsgo_field', 'released_cache_store'),
    ('import_letsgo_field', 'released_door_panels'),
    ('import_letsgo_field', 'wall_kind'),
    ('import_letsgo_field', 'world'),
    # import_letsgo_kit
    ('import_letsgo_kit', '_primitives'),
    ('import_letsgo_kit', 'leaf_bone'),
    ('import_letsgo_kit', 'norms'),
    ('import_letsgo_kit', 'piece_of_leaves'),
    ('import_letsgo_kit', 'piece_from_tris'),
    ('scenery_kinds', 'is_glass'),
    ('scenery_kinds', 'is_see_through_glass'),
    ('import_letsgo_kit', 'blend5_mode'),
    ('import_letsgo_kit', 'blend5_split'),
    ('import_letsgo_kit', 'whole_model'),
    # lane_fit
    ('lane_fit', '_runs'),
    ('lane_fit', 'fit'),
    ('lane_fit', 'laid'),
    ('lane_fit', 'length_fit'),
    ('lane_fit', 'model_lines'),
    ('lane_fit', 'move'),
    ('lane_fit', 'rail_table'),
    ('lane_fit', 'row_of'),
    # mips
    ('mips', '_coverage'),
    ('mips', '_dfd'),
    ('mips', '_half'),
    ('mips', 'chain'),
    ('mips', 'clamp_ramps'),
    ('mips', 'is_ktx2'),
    ('mips', 'file_stamps'),
    ('mips', 'ktx2'),
    ('mips', 'picture'),
    ('mips', 'rehash_manifest'),
    ('mips', 'rewrite_glb'),
    # register_areas
    ('register_areas', 'world'),
    ('register_areas', 'world_path'),
    # scenery_kinds
    ('scenery_kinds', 'door_kind'),
    ('scenery_kinds', 'door_node'),
    ('scenery_kinds', 'is_building_sign'),
    ('scenery_kinds', 'is_door_node'),
    ('scenery_kinds', 'is_fence_node'),
    ('scenery_kinds', '_node_says'),
    ('scenery_kinds', 'is_foot_part'),
    ('scenery_kinds', 'is_sign_node'),
    ('scenery_kinds', 'is_statue_stone'),
    ('scenery_kinds', 'kind'),
    ('scenery_kinds', 'standing_piece'),
    ('scenery_kinds', 'table'),
    # step_clock
    ('step_clock', 'startup'),
    ('step_clock', 'tally'),
    # tree_crowns
    ('tree_crowns', 'Report.__init__'),
    ('tree_crowns', 'Report.note'),
    ('tree_crowns', '_Join.__init__'),
    ('tree_crowns', '_Join.find'),
    ('tree_crowns', '_Join.join'),
    ('tree_crowns', '_Mesh.__init__'),
    ('tree_crowns', '_Mesh.corners'),
    ('tree_crowns', '_Mesh.nearest'),
    ('tree_crowns', '_Mesh.pool'),
    ('tree_crowns', '_index_pattern'),
    ('tree_crowns', '_key_tris'),
    ('tree_crowns', '_nearest'),
    ('tree_crowns', '_onto'),
    ('tree_crowns', '_pair_trunk'),
    ('tree_crowns', '_same'),
    ('tree_crowns', '_split'),
    ('tree_crowns', '_trunks'),
    ('tree_crowns', '_unmatched'),
    ('tree_crowns', 'bound'),
    ('tree_crowns', 'fit'),
    ('tree_crowns', 'owners'),
    ('tree_crowns', 'trees'),
    ('tree_crowns', 'ulp'),
    ('tree_crowns', 'umeyama'),
    # world_fit
    ('world_fit', '_bbox'),
    ('world_fit', '_components'),
    ('world_fit', '_edge_steps'),
    ('world_fit', 'low_samples_many'),
    ('world_fit', 'bone_path'),
    ('world_fit', 'building_boxes'),
    ('world_fit', 'door_face'),
    ('world_fit', 'doors'),
    ('world_fit', 'glb_triangles'),
    ('world_fit', 'is_door'),
    ('world_fit', 'mat_mul'),
    ('world_fit', 'node_matrix'),
    ('world_fit', 'parts'),
    ('world_fit', 'tile_face'),
)


def _data_digest(h, names, folder=HERE):
    for name in names:
        with open(os.path.join(folder, name), 'rb') as f:
            h.update(('data:%s\n' % name).encode() + f.read())


def door_table_digest(folder=HERE):
    """What the door table's key reads of the importer: the named functions' source (and the constants they use), the data files, the version."""
    import step_reach
    h = hashlib.sha256()
    h.update(('door-table-version:%d\n' % DOOR_TABLE_CACHE_VERSION).encode())
    h.update(step_reach.named_digest(DOOR_TABLE_FUNCTIONS, folder).encode())
    _data_digest(h, DOOR_TABLE_DATA, folder)
    return h.hexdigest()


def released_digest(folder=HERE):
    """The released step's: the pinned released importer (every .py of tools/letsgo_released), the rewrites' named functions, the data files, the version."""
    import step_reach
    h = hashlib.sha256()
    h.update(('released-version:%d\n' % RELEASED_CACHE_VERSION).encode())
    pinned = os.path.join(folder, '..', 'letsgo_released')
    for name in sorted(os.listdir(pinned)):
        if name.endswith('.py') and not name.startswith('test_'):
            with open(os.path.join(pinned, name), 'rb') as f:
                h.update(('pinned:%s\n' % name).encode() + f.read())
    h.update(step_reach.named_digest(RELEASED_FUNCTIONS, folder).encode())
    _data_digest(h, RELEASED_DATA, folder)
    return h.hexdigest()


def prune(cache, name, keep=2):
    """Keeps the `keep` newest entries called `name` (by modified time) and removes the older: the disk is not for old keys (an entry is 47 MB)."""
    prefix = name + '-'
    mine = [e for e in os.scandir(cache) if e.name.startswith(prefix) and '.part' not in e.name]
    mine.sort(key=lambda e: e.stat().st_mtime_ns, reverse=True)
    for e in mine[keep:]:
        shutil.rmtree(e.path) if e.is_dir() else os.remove(e.path)
    return [e.name for e in mine[keep:]]


def romfs_identity(romfs):
    """sha256 of the game's model files as listed: each file of bin/archive/field (name, size, modified time) and the zone names file."""
    h = hashlib.sha256()
    field = os.path.join(romfs, 'bin', 'archive', 'field')
    for name in sorted(os.listdir(field)):
        path = os.path.join(field, name)
        st = os.stat(path)
        h.update(('field:%s:%d:%d\n' % (name, st.st_size, st.st_mtime_ns)).encode())
        if os.path.isdir(path):      # the files inside an area's folder are the game's too (the folder's own time does not move when one changes)
            for sub in sorted(os.listdir(path)):
                st = os.stat(os.path.join(path, sub))
                h.update(('field:%s/%s:%d:%d\n' % (name, sub, st.st_size, st.st_mtime_ns)).encode())
    z = os.path.join(romfs, ZONE_NAMES)
    if os.path.exists(z):
        st = os.stat(z)
        h.update(('zones:%d:%d\n' % (st.st_size, st.st_mtime_ns)).encode())
    return h.hexdigest()


def key(*parts):
    h = hashlib.sha256()
    for p in parts:
        h.update(repr(p).encode() + b'\n')
    return h.hexdigest()[:40]


def entry_path(cache, name, k):
    return os.path.join(cache, '%s-%s' % (name, k))


def put_file(cache, name, k, src):
    """Stores the file `src` as entry `name`, key `k` (written whole)."""
    dst = entry_path(cache, name, k)
    tmp = dst + '.part%d' % os.getpid()
    shutil.copyfile(src, tmp)
    os.replace(tmp, dst)


def get_file(cache, name, k, dst):
    """Copies the entry to `dst` and returns True; False when there is none under this key."""
    src = entry_path(cache, name, k)
    if not os.path.isfile(src):
        return False
    shutil.copyfile(src, dst)
    return True


class HashMemory:
    """The sha256 of files, remembered by (path, size, modified time) in the cache folder: a file whose size and time are those it had when it was
    hashed is not read again, so a manifest's rehash reads only the files that changed. The hash returned is always the file's own: a file of
    another size or time is read and its new hash remembered."""

    def __init__(self, cache):
        self.path = os.path.join(cache, 'file-hashes.json')
        self.seen = {}
        if os.path.exists(self.path):
            with open(self.path, encoding='utf-8') as f:
                self.seen = json.load(f)
        self.dirty = False

    def sha256(self, path):
        st = os.stat(path)
        k = os.path.abspath(path)
        mine = self.seen.get(k)
        if mine and mine[0] == st.st_size and mine[1] == st.st_mtime_ns:
            return mine[2]
        h = hashlib.sha256()
        with open(path, 'rb') as f:
            for chunk in iter(lambda: f.read(1 << 20), b''):
                h.update(chunk)
        self.seen[k] = [st.st_size, st.st_mtime_ns, h.hexdigest()]
        self.dirty = True
        return h.hexdigest()

    def save(self):
        if not self.dirty:
            return
        tmp = self.path + '.part%d' % os.getpid()
        with open(tmp, 'w', encoding='utf-8') as f:
            json.dump(self.seen, f)
        os.replace(tmp, self.path)
        self.dirty = False


class ReadSignatures:
    """What a reader read of a map's height file, kept by (the sha256 of that file as the folder holds it after the wet rules, the reader): the
    view of it the reader's import took BEFORE the wet rules raised cells (the file in the folder is the raised one, which no reader read). A later
    run compares the view of the map made again with the one recorded for the file it replaces: the same view, and the reader is kept. A file with
    no record (the first run, or any folder a run with a cache did not leave) has none, and its readers are made again, as without a cache."""

    def __init__(self, cache):
        self.path = os.path.join(cache, 'read-signatures.json')
        self.seen = {}
        if os.path.exists(self.path):
            with open(self.path, encoding='utf-8') as f:
                self.seen = json.load(f)

    @staticmethod
    def name(file_sha, reader):
        return '%s|%s' % (file_sha, reader)

    def get(self, file_sha, reader):
        return self.seen.get(self.name(file_sha, reader))

    def put(self, file_sha, reader, signature):
        self.seen[self.name(file_sha, reader)] = signature

    def save(self):
        tmp = self.path + '.part%d' % os.getpid()
        with open(tmp, 'w', encoding='utf-8') as f:
            json.dump(self.seen, f)
        os.replace(tmp, self.path)
