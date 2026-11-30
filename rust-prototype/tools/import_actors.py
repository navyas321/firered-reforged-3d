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
# The objects and triggers come from the world import's one list (BL-3017 SO-1), so the script runner and the
# world can never disagree about who exists. The map files are still read for the provenance hashes.
for m in world['maps']: read('data/maps/'+m['source']+'/map.json')
symbols = set()
for m in world['maps']:
    for obj in m['objects']:
        symbols.update([obj['flag'],obj['movement'],obj['trainer_type']])
    for event in m['coord_events']:
        if event['type']=='trigger': symbols.update([event['var'],event['var_value']])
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
    objects = [dict(local_id=o['local_id'],at=o['at'],elevation=o['elevation'],
        flag=value(o['flag']),movement=value(o['movement']),graphics=o['graphics'],script=o['script'],
        trainer_type=value(o['trainer_type']), trainer_sight=value(o['trainer_sight'])) for o in m['objects']]
    coords = [dict(at=e['at'],elevation=e['elevation'],variable=value(e['var']),
        value=value(e['var_value']),script=e['script']) for e in m['coord_events'] if e['type']=='trigger']
    maps[m['id']] = dict(number=numbers[m['source']],script=m['source']+'_MapScripts',objects=objects,coords=coords)
for path in ['src/script_movement.c','src/event_object_movement.c','src/script.c','src/scrcmd.c','src/field_control_avatar.c']:
    read(path)
(ROOT/'data/actors.json').write_text(json.dumps(dict(revision=REV,maps=maps),indent=2)+'\n')
(ROOT/'data/actors-provenance.json').write_text(json.dumps(dict(revision=REV,sources=sources,status='Native partial actor/scene port; detailed fidelity unverified.'),indent=2)+'\n')
print('Imported',sum(len(m['objects']) for m in maps.values()),'objects and',sum(len(m['coords']) for m in maps.values()),'coordinate triggers')
