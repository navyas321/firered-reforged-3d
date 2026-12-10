"""Import pinned original object templates and coordinate event metadata."""
import hashlib, json, re, subprocess, os
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
REF = ROOT/'reference/pokefirered'
REV = '037335f4c725d7c9aecdac87066f2002b4bd7e14'
assert subprocess.check_output(['git','-C',str(REF),'rev-parse','HEAD'],text=True).strip() == REV
sources = {}
def read(path):
    raw = (REF/path).read_bytes()
    sources[path] = hashlib.sha256(raw).hexdigest()
    return raw.decode()
world = json.loads((ROOT/'data/world.json').read_text(encoding='utf-8'))
groups = json.loads(read('data/maps/map_groups.json'))
numbers = {name:[g,n] for g,group in enumerate(groups['group_order']) for n,name in enumerate(groups[group])}
originals = {m['id']:json.loads(read('data/maps/'+m['source']+'/map.json')) for m in world['maps']}
symbols = set()
for m in world['maps']:
    for obj in m['npcs']:
        symbols.update([obj['flag'],obj['movement'],obj['trainer_type']])
    for event in m['coords']:
        if event['type']=='trigger': symbols.update([event['var'],event['var_value']])
    for hidden in m.get('hidden_items',[]): symbols.add(hidden['flag'])
# RC-10 (BL-3140): what a map's own entering script (MAP_SCRIPT_ON_TRANSITION, with the labels of the same file it
# calls or jumps to) does to its people: the flags it sets or clears and the objects it places, retypes, adds or
# removes. Such a person is not drawn from a neighbouring map, since entering may change it.
TOUCH_FLAG = re.compile(r'^\s*(?:setflag|clearflag)\s+(\w+)', re.M)
TOUCH_OBJECT = re.compile(r'^\s*(?:setobjectxyperm|setobjectmovementtype|addobject|removeobject|setobjectxy)\s+(\w+)', re.M)
JUMP = re.compile(r'^\s*(?:call|goto|call_if_\w+|goto_if_\w+)\b[^\n]*?(\w+)\s*$', re.M)
def entry_touches(source):
    path = 'data/maps/'+source+'/scripts.inc'
    if not (REF/path).exists(): return [], []
    text = read(path)
    bodies = {}
    for part in re.split(r'^(?=\w+::)', text, flags=re.M):
        head = re.match(r'(\w+)::', part)
        if head: bodies[head.group(1)] = part
    first = re.search(r'map_script\s+MAP_SCRIPT_ON_TRANSITION\s*,\s*(\w+)', text)
    if not first: return [], []
    seen, todo, flags, objects = set(), [first.group(1)], [], []
    while todo:
        label = todo.pop()
        if label in seen or label not in bodies: continue
        seen.add(label)
        body = bodies[label]
        flags += TOUCH_FLAG.findall(body)
        objects += TOUCH_OBJECT.findall(body)
        todo += JUMP.findall(body)
    alias = dict(re.findall(r'^\s*\.equ\s+(\w+)\s*,\s*(\w+)', text, re.M))
    flags = [alias.get(f, f) for f in flags]
    return sorted({f for f in flags if f.startswith('FLAG_')}), sorted({alias.get(o, o) for o in objects})
entry = {m['id']: entry_touches(m['source']) for m in world['maps']}
for flags, _ in entry.values(): symbols.update(flags)
symbols = sorted(s for s in symbols if re.fullmatch(r'[A-Z][A-Z0-9_]*',s))
headers = ['constants/flags.h','constants/vars.h','constants/event_object_movement.h', 'constants/trainer_types.h']
source = '\n'.join('#include "'+h+'"' for h in headers)+'\n'
for h in headers: read('include/'+h)
source += '\n'.join('NATIVE_VALUE_'+s+' '+s for s in symbols)
process = subprocess.run(['C:/msys64/mingw64/bin/gcc.exe','-E','-P','-x','c','-I',str(REF/'include'),'-'],input=source,text=True,capture_output=True,env=dict(os.environ,PATH='C:/msys64/mingw64/bin;'+os.environ['PATH']))
if process.returncode: raise RuntimeError(process.stderr)
pre = process.stdout
values = {}
for name,expr in re.findall(r'^NATIVE_VALUE_(\w+) (.*)$',pre,re.M):
    if not re.fullmatch(r'[0-9a-fA-FxX()+ \-*/|&<>]+',expr): raise ValueError(expr)
    values[name] = int(eval(expr,{'__builtins__':{}},{}))
def value(s): return values[s] if s in values else int(s,0)
maps = {}
for m in world['maps']:
    # The world's own list (SO-1): the same objects, by the same local ids, with FireRed's numbers for the runner.
    # Each object's movement range (#87) is not in it: that alone is read from the original object, by its local id.
    orig = dict(enumerate(originals[m['id']]['object_events'], 1))
    objects = [dict(local_id=obj['local_id'],at=obj['at'],elevation=obj['elevation'],
            flag=value(obj['flag']),movement=value(obj['movement']),graphics=obj['graphics'],script=obj['script'],
            trainer_type=value(obj['trainer_type']), trainer_sight=value(obj['trainer_sight']),
            # event_object_movement.c IsCoordOutsideObjectEventMovementRange: 0 means no limit on that axis.
            range=[value(str(orig[obj['local_id']].get('movement_range_x', 0))),value(str(orig[obj['local_id']].get('movement_range_y', 0)))])
        for obj in m['npcs']]
    coords = [dict(at=e['at'],elevation=e['elevation'],variable=value(e['var']),
        value=value(e['var_value']),script=e['script']) for e in m['coords'] if e['type']=='trigger']
    # The map's entry scripts' flags and objects (#87), the objects by the world's local names.
    names = {obj['local_name']: obj['local_id'] for obj in m['npcs'] if obj.get('local_name')}
    flags, touched = entry[m['id']]
    entry_objects = sorted({names[t] if t in names else int(t,0) for t in touched if t in names or re.fullmatch(r'\d+|0x[0-9a-fA-F]+',t)})
    # The hidden items (SO-8): the cell, its height, the item by name, its own flag by number (GetHiddenItemAttr's
    # HIDDEN_ITEM_FLAG is the FLAG_HIDDEN_ITEM_ constant's own value), how many and whether it lies underfoot.
    hidden = [dict(at=h['at'],elevation=h['elevation'],item=h['item'],flag=value(h['flag']),quantity=h['quantity'],
        underfoot=h['underfoot']) for h in m.get('hidden_items',[])]
    maps[m['id']] = dict(number=numbers[m['source']],script=m['source']+'_MapScripts',objects=objects,coords=coords,
        entry_flags=sorted({value(f) for f in flags}),entry_objects=entry_objects,hidden=hidden)
# The graphics whose info says `.inanimate = TRUE` (item balls, boulders, cut trees, fossils: a thing, not a person; no one speaks as it).
info = read('src/data/object_events/object_event_graphics_info.h')
info_inanimate = {}
for name, body in re.findall(r'gObjectEventGraphicsInfo_(\w+) = \{(.*?)\n\};', info, re.S):
    found = re.findall(r'\.inanimate = (TRUE|FALSE),', body)
    if len(found) != 1: raise ValueError('gObjectEventGraphicsInfo_' + name + ' has no single .inanimate')
    info_inanimate[name] = found[0] == 'TRUE'
inanimate = sorted(g for g, i in re.findall(r'\[(OBJ_EVENT_GFX_\w+)\]\s*=\s*&gObjectEventGraphicsInfo_(\w+)', read('src/data/object_events/object_event_graphics_info_pointers.h')) if info_inanimate[i])
for path in ['src/script_movement.c','src/event_object_movement.c','src/script.c','src/scrcmd.c','src/field_control_avatar.c']:
    read(path)
(ROOT/'data/actors.json').write_text(json.dumps(dict(revision=REV,inanimate=inanimate,maps=maps),indent=2)+'\n')
(ROOT/'data/actors-provenance.json').write_text(json.dumps(dict(revision=REV,sources=sources,status='Native partial actor/scene port; detailed fidelity unverified.'),indent=2)+'\n')
print('Imported',sum(len(m['objects']) for m in maps.values()),'objects,',sum(len(m['coords']) for m in maps.values()),'coordinate triggers and',sum(len(m['hidden']) for m in maps.values()),'hidden items')
