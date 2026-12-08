import re,os,json,sys
B='reference/pokefirered/'
def defs(path,prefix):
    d={}
    for l in open(B+path,encoding='utf-8'):
        m=re.match(r'#define\s+(%s\w+)\s+(\S+)'%prefix,l)
        if m: d[m.group(1)]=m.group(2)
    return d
def val(d,k,depth=0):
    v=d.get(k,k)
    try: return int(v,0)
    except: pass
    if v in d and depth<8: return val(d,v,depth+1)
    m=re.match(r'\((\w+)\s*\+\s*(\w+)\)',v)
    return int(v,0)
MT=defs('include/constants/metatile_labels.h','METATILE_')
FL=defs('include/constants/flags.h','FLAG_')
VR=defs('include/constants/vars.h','VAR_')
labels={}
def readinc(p):
    cur=None
    for l in open(p,encoding='utf-8'):
        l=l.rstrip('\n')
        m=re.match(r'^(\w+)::',l)
        if m: cur=m.group(1); labels[cur]=[]; continue
        if cur and l.strip(): labels[cur].append(re.sub(r'@.*','',l).strip())
for f in os.listdir(B+'data/scripts'):
    if f.endswith('.inc'): readinc(B+'data/scripts/'+f)
for m in os.listdir(B+'data/maps'):
    p=B+'data/maps/'+m+'/scripts.inc'
    if os.path.exists(p): readinc(p)
def cells(label,seen=None):
    out=[]
    for l in labels[label]:
        m=re.match(r'setmetatile\s+(\d+),\s*(\d+),\s*(\w+),\s*(\d+)',l)
        if m: out.append((int(m.group(1)),int(m.group(2)),val(MT,m.group(3)),int(m.group(4))))
        elif re.match(r'call\s+(\w+)',l) and not l.startswith('call_'):
            out+=cells(re.match(r'call\s+(\w+)',l).group(1))
        elif l in('return','end') or l.startswith('goto '): break
    return out
def fmt(cs): return '&['+', '.join('(%d, %d, 0x%x, %s)'%(x,y,m,'true' if i else 'false') for x,y,m,i in cs)+']'
def flag(k): return '0x%x'%val(FL,k)

def silph():
    opens={}
    for l in labels['EventScript_OpenDoor']:
        m=re.match(r'call_if_eq VAR_TEMP_1, (\d+), (\w+)',l)
        if m: opens[int(m.group(1))]=m.group(2)
    rows=[]
    for k in sorted(labels):
        m=re.match(r'(SilphCo_\d+F)_EventScript_Door\d*$',k)
        if not m: continue
        n=None;fl=None
        for l in labels[k]:
            a=re.match(r'setvar VAR_TEMP_1, (\d+)',l)
            if a: n=int(a.group(1))
            b=re.match(r'setvar VAR_0x8004, (\w+)',l)
            if b: fl=b.group(1)
        o=opens[n]; c=o.replace('Open','Close')
        rows.append('    SilphDoor { map: "%s", script: "%s", flag: %s, open: %s, closed: %s },'%(m.group(1),k,flag(fl),fmt(cells(o)),fmt(cells(c))))
    return rows
def mansion():
    rows=[]
    for fl,mp in (('1F','PokemonMansion_1F'),('2F','PokemonMansion_2F'),('3F','PokemonMansion_3F'),('B1F','PokemonMansion_B1F')):
        # the statue script of the floor
        st=[k for k in labels if k.startswith(mp+'_EventScript_') and 'Statue' in k]
        sc=[k for k in labels if k.startswith(mp+'_EventScript_')]
        rows.append('    MansionFloor { map: "%s", statues: &%s, pressed: %s, reset: %s },'%(mp,json.dumps(sorted(st)),fmt(cells('PokemonMansion_EventScript_PressSwitch_'+fl)),fmt(cells('PokemonMansion_EventScript_ResetSwitch_'+fl))))
    return rows
if __name__=='__main__':
    which=sys.argv[1]
    print('\n'.join(globals()[which]()))

def cinnabar():
    rows=[]
    P='CinnabarIsland_Gym_EventScript_'
    for n in range(1,7):
        q=labels[P+'Quiz%d'%n]
        ans=None
        for l in q:
            m=re.match(r'goto_if_eq VAR_RESULT, (YES|NO), \w+(Correct|Incorrect)$',l)
            if m and m.group(2)=='Correct': ans=m.group(1)
        trainer=[l for l in labels[P+'Quiz%dIncorrect'%n] if l.startswith('goto_if_not_defeated')][0].split()[1].rstrip(',')
        fl=[l for l in labels[P+'Quiz%dComplete'%n] if l.startswith('setflag')][0].split()[1]
        rows.append('    Quiz { left: "%sQuiz%dLeft", right: "%sQuiz%dRight", yes_is_right: %s, flag: %s, trainer: "%s", open: %s },'%(P,n,P,n,'true' if ans=='YES' else 'false',flag(fl),trainer,fmt(cells(P+'OpenDoor%d'%n))))
    return rows

def victory():
    rows=[]
    for mp,sw in (('VictoryRoad_1F',['VictoryRoad_1F_EventScript_FloorSwitch']),('VictoryRoad_2F',['VictoryRoad_2F_EventScript_FloorSwitch1','VictoryRoad_2F_EventScript_FloorSwitch2']),('VictoryRoad_3F',['VictoryRoad_3F_EventScript_FloorSwitch'])):
        for s in sw:
            var=[l for l in labels[s] if l.startswith('setvar')][0].split()[1].rstrip(',')
            op=cells(s)
            # the barrier the OnLoad puts back until the switch is pressed: the same cells, closed
            on=[k for k in labels if k.startswith(mp+'_EventScript_SetRockBarrier')]
            allc=[]
            for k in on: allc.append((k,cells(k)))
            closed=[c for k,cs in allc for c in cs if (c[0],c[1]) in [(o[0],o[1]) for o in op]]
            rows.append('    FloorSwitch { map: "%s", script: "%s", var: 0x%x, closed: %s, open: %s },'%(mp,s,val(VR,var),fmt(closed),fmt(op)))
    return rows

def vermilion():
    P='VermilionCity_Gym_EventScript_'
    out=[]
    for n,l in (('BEAMS_ON',P+'SetBeamsOn'),('HALF',P+'SetOneBeamOff'),('OFF',P+'SetBeamsOff')):
        out.append('pub const %s: &[Cell4] = %s;'%(n,fmt(cells(l))))
    out.append('pub const FLAG_FOUND_BOTH: u16 = %s;'%flag('FLAG_FOUND_BOTH_VERMILION_GYM_SWITCHES'))
    out.append('pub const FLAG_FOUND_FIRST: u16 = %s;'%'0x1')
    return out

def write():
    o=['//! Tables read from the pinned decomp for the puzzle tests: the metatiles each script sets (`setmetatile x, y, metatile, impassable`), with the',
       '//! numbers of the flags and variables they use, resolved from include/constants (generated by reading data/scripts and data/maps/<Map>/scripts.inc; not',
       '//! from this game\'s data). A cell is (x, y, metatile, impassable).','',
       'pub type Cell4 = (i32, i32, u16, bool);','',
       'pub struct SilphDoor { pub map: &\'static str, pub script: &\'static str, pub flag: u16, pub open: &\'static [Cell4], pub closed: &\'static [Cell4] }',
       'pub struct MansionFloor { pub map: &\'static str, pub statues: &\'static [&\'static str], pub pressed: &\'static [Cell4], pub reset: &\'static [Cell4] }',
       'pub struct Quiz { pub left: &\'static str, pub right: &\'static str, pub yes_is_right: bool, pub flag: u16, pub trainer: &\'static str, pub open: &\'static [Cell4] }',
       'pub struct FloorSwitch { pub map: &\'static str, pub script: &\'static str, pub var: u16, pub closed: &\'static [Cell4], pub open: &\'static [Cell4] }','']
    o+=vermilion()
    for n in ['FLAG_POKEMON_MANSION_SWITCH_STATE','FLAG_HIDE_SILPH_CO_5F_CARD_KEY','FLAG_HIDE_SEAFOAM_B3F_BOULDER_1','FLAG_HIDE_SEAFOAM_B3F_BOULDER_2','FLAG_STOPPED_SEAFOAM_B3F_CURRENT','FLAG_HIDE_SEAFOAM_B4F_BOULDER_1','FLAG_HIDE_SEAFOAM_B4F_BOULDER_2','FLAG_STOPPED_SEAFOAM_B4F_CURRENT','FLAG_DEFEATED_BLAINE']:
        o.append('pub const %s: u16 = %s;'%(n,flag(n)))
    o.append('')
    o.append('pub const SILPH_DOORS: &[SilphDoor] = &[');o+=silph();o.append('];')
    o.append('pub const MANSION: &[MansionFloor] = &[');o+=mansion();o.append('];')
    o.append('pub const QUIZZES: &[Quiz] = &[');o+=cinnabar();o.append('];')
    o.append('pub const FLOOR_SWITCHES: &[FloorSwitch] = &[');o+=victory();o.append('];')
    open('src/field_screen/puzzle_cells.rs','w',encoding='utf-8',newline='\n').write('\n'.join(o)+'\n')
