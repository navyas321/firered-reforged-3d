"""Offline MP2K rendering of the local ROM's field, battle and victory themes; never opens an audio device."""
import array, hashlib, json, os, pathlib, struct, subprocess, sys, tempfile, wave
ROOT=pathlib.Path(__file__).resolve().parents[1]
TOOL=ROOT/'reference/gba-audio-tools'
REV='45e84ba8a5a47b22e56dac7e4e87b1ac605bcb19'
sys.path.insert(0,str(pathlib.Path(__file__).resolve().parent));import music_patch  # music-as-the-gba
def tool_revision():
    # A git checkout (fetch-music-reference.ps1) or the copy bundled into setup, which carries a REVISION file.
    if (TOOL/'REVISION').exists():return (TOOL/'REVISION').read_text().strip()
    return subprocess.check_output(['git','-C',str(TOOL),'rev-parse','HEAD'],text=True).strip()
assert tool_revision()==REV
library=TOOL/'src/gba_audio/_native-local.pyd';stamp=library.with_name('_native-local.pyd.patch')
# music-as-the-gba: the library is the pinned renderer with FireRed's own mixing stage (tools/music_patch.py), built from a patched COPY of the source. A library
# built from another patch (or none) is rebuilt when a compiler is here; Setup's own payload carries one built and stamped by installer/make_payload.py.
_stale=library.exists() and (not stamp.exists() or stamp.read_text().strip()!=music_patch.patch_id())
if not library.exists() or (_stale and os.path.exists('C:/msys64/mingw64/bin/gcc.exe')):
    with tempfile.TemporaryDirectory(prefix='gba-audio-core-') as work:  # the copy goes when the build ends (temp-leftovers)
        core=music_patch.patch_core(TOOL/'core',pathlib.Path(work)/'core');env=os.environ.copy();env['PATH']='C:/msys64/mingw64/bin;'+env.get('PATH','')
        sources=['extractor/extractor.c','extractor/extractor_mp2k.c','extractor/extractor_webfoot.c','mp2k/mp2k.c','webfoot/webfoot.c']
        subprocess.run(['C:/msys64/mingw64/bin/gcc.exe','-shared','-O2','-DGBA_AUDIO_BUILD_SHARED','-I'+str(core),*[str(core/s) for s in sources],'-o',str(library)],env=env,check=True)
        stamp.write_text(music_patch.patch_id())
sys.path.insert(0,str(TOOL/'src'))
from gba_audio.native import extract_songs, FMT_MP2K, Mp2kRenderer, MP2K_SAMPLE_RATE
CHUNK=2048
CAP=300*MP2K_SAMPLE_RATE  # the longest song with its opening and two passes is far shorter
FADE=512  # frames (16 ms) at the repeat's end that are blended so the repeat joins without a click
def level(a,start,end):
    """How loud frames start..end are (left channel, every 16th frame)."""
    v=a[2*start:2*end:32]
    return (sum(x*x for x in v)/max(1,len(v)))**0.5
def end_frame(pak,loops):
    """The exact frame a looping song stops after `loops` full passes (no fade), or None for a song that
    ends on its own: found by chunks, then frame by frame through the last chunk."""
    r=Mp2kRenderer(pak,0,loop_count=loops,fade_ms=0);frames=0
    while not r.ended and frames<CAP:
        r.render(CHUNK);frames+=CHUNK
    r.close()
    if not r.ended:return None
    r=Mp2kRenderer(pak,0,loop_count=loops,fade_ms=0);done=0
    while done<frames-CHUNK:
        r.render(CHUNK);done+=CHUNK
    while True:
        r.render(1)
        if r.ended:break
        done+=1
    r.close()
    return done
def render(pak,frames):
    """Exactly `frames` stereo frames of the song played twice through (MU-15: the second pass is the
    repeat, its start already holding the notes still sounding from the first)."""
    r=Mp2kRenderer(pak,0,loop_count=2,fade_ms=0);chunks=[];done=0
    while done<frames:
        n=min(CHUNK,frames-done);chunks.append(r.render(n));done+=n
    r.close()
    return b''.join(chunks)
rom=(ROOT/'rom/firered_usa.gba').read_bytes()  # the player's own file, copied here by Setup (BL-2990)
assert hashlib.sha1(rom).hexdigest() in ('41cb23d8dccc8ebd7c649cd8fbb58eeace6e2fdc','dd5945db9b930750cb39d00c84da8571feebf417')  # also accept USA Rev 1
SYMBOLS='firered_rev1.tsv' if rom is not None and hashlib.sha1(rom).hexdigest()=='dd5945db9b930750cb39d00c84da8571feebf417' else 'firered.tsv'  # Rev 1 addresses differ
symbols={}
for line in (ROOT/'data/symbols'/SYMBOLS).read_text().splitlines():
    f=line.split('	')
    if len(f)>=3 and not line.startswith('#'):symbols[f[-1]]=int(f[0],16)
SONG_TABLE=symbols['gSongTable']-0x08000000  # song table address from symbols, so it works for every revision
out=ROOT/'assets/music';out.mkdir(parents=True,exist_ok=True)
provenance={'renderer':'https://github.com/mudassarzahid/gba-audio-tools','revision':REV,'rom_sha1':hashlib.sha1(rom).hexdigest(),'songs':{}}
# (song id from include/constants/songs.h, file name, symbol, shortest believable render in seconds)
SONGS=[(300,'pallet','mus_pallet',10),(291,'route1','mus_route1',10),
       (298,'battle_wild','mus_vs_wild',10),(297,'battle_trainer','mus_vs_trainer',10),
       (311,'victory_wild','mus_victory_wild',3),(310,'victory_trainer','mus_victory_trainer',3),
       # The song under "Gotcha! ... was caught!" and the lines after it (battle_message.c 475, PLAY_BGM MUS_CAUGHT).
       (322,'caught','mus_caught',3),
       # NEW GAME's opening (oak_speech.c): the controls guide, the adventure pages and the exit (OAK's own song is MUS_ROUTE24,
       # 292, one of the map songs below).
       (323,'new_game_instruct','mus_new_game_instruct',3),(324,'new_game_intro','mus_new_game_intro',3),(325,'new_game_exit','mus_new_game_exit',1)]
# A trainer's song when he spots the player (PlayTrainerEncounterMusic: MUS_ENCOUNTER_ROCKET, GIRL, BOY), by number like the map songs.
SONGS+=[(283,'song-283',None,3),(284,'song-284',None,3),(285,'song-285',None,3)]
# U1: every song today's maps play, by its number in the song table (never by FireRed's name for it), as
# music.rs MAP_SONGS names them; Pallet Town's and Route 1's are the two above.
MAP_SONGS=[264,273,274,275,280,287,288,289,292,293,294,301,303,304,306,308,309,313,314]
# Recipe 8: the songs the scripts of the walked maps ask for by number (playbgm, fadenewbgm, savebgm):
# MUS_FOLLOW_ME, MUS_JIGGLYPUFF, MUS_OAK, MUS_SURF, MUS_ENCOUNTER_RIVAL, MUS_RIVAL_EXIT, MUS_ENCOUNTER_GYM_LEADER (music.rs MAP_SONGS names
# them; MUS_ENCOUNTER_ROCKET, 283, is rendered with the trainers' songs).
MAP_SONGS+=[272,276,302,305,315,316,342]
# Recipe 9: MUS_CYCLING (282), the song riding plays where FireRed's Overworld_MusicCanOverrideMapMusic allows it (music.rs BIKE_SONG,
# RD-5). Like the scene songs below it takes the real file's own length: any length over a second is believable.
MAP_SONGS+=[282]
# Recipe 10: the songs of Silph Co. (MUS_SILPH, 307) and Cinnabar Island with its Lab (MUS_CINNABAR, 279), the maps of stretches 6 and 7
# (music.rs MAP_SONGS names them).
MAP_SONGS+=[279,307]
# Recipe 10 too: MUS_VS_LEGEND (341), the song StartLegendaryBattle plays for ARTICUNO, ZAPDOS and MOLTRES (music.rs LEGEND_SONG).
MAP_SONGS+=[341]
# Recipe 11: the songs of One, Two and Three Island with their Pokemon Center (MUS_SEVII_123, 335, and MUS_NET_CENTER, 328, One Island's) and of
# Mt. Ember's caves (MUS_SEVII_CAVE, 331), the maps of the first Sevii visit (music.rs MAP_SONGS names them).
MAP_SONGS+=[328,331,335]
# Recipe 11, 0.23.0: the songs of Four to Seven Island (MUS_SEVII_45, 336, and MUS_SEVII_67, 337), of the routes and places between them (MUS_SEVII_ROUTE, 333),
# of Six and Seven Island's dungeons and ruins (MUS_SEVII_DUNGEON, 334) and of the Trainer Tower (MUS_TRAINER_TOWER, 344).
MAP_SONGS+=[333,334,336,337,344]
# 0.24.0: MUS_ENCOUNTER_DEOXYS (343), the song DEOXYS rises to on Birth Island.
MAP_SONGS+=[343]
# Recipe 12: MUS_VICTORY_ROAD (295: Route 23, the Indigo Plateau, Lance's and the Champion's rooms) and MUS_SLOW_PALLET (345: the Hall of Fame),
# the songs of stretch 8's maps (music.rs MAP_SONGS names them).
# MUS_CREDITS (290) is the song of the credits' scene at the Indigo Plateau's door (IndigoPlateau_Exterior's OnTransition and DoCredits).
MAP_SONGS+=[295,345,290]
# Recipe 13: MUS_VS_MEWTWO (340), the song StartLegendaryBattle plays for MEWTWO in Cerulean Cave (music.rs MEWTWO_SONG); the cave's own song,
# MUS_ROCKET_HIDEOUT (274), is rendered already.
MAP_SONGS+=[340]
# The promo reel's tune (D-1266): MUS_TITLE (278), the Title Screen theme; the film mode's
# music take (reel.rs, `--reel music --song MUS_TITLE`) asks the game's sound engine for it. No map plays it; a game install made before this
# line renders them by running this stage again (no recipe number was added: the installer's fixtures are the coordinator's).
MAP_SONGS+=[278]
# Recipe 15 (1.2.0, row "boss-battle-songs"): the songs FireRed picks by the trainer's class (music.rs trainer_battle_song, trainer_victory_song):
# MUS_VS_GYM_LEADER (296: a Gym Leader and the Elite Four), MUS_VS_CHAMPION (299) and MUS_VICTORY_GYM_LEADER (312: after a Gym Leader or the Champion).
MAP_SONGS+=[296,299,312]
# Recipe 16 (1.3.2, row "every-song-firered-can-reach"): the four songs FireRed reaches that none of the lists above render: MUS_SCHOOL (267, the Sevault Canyon house's
# scripts), MUS_TITLE (278, the title screen), MUS_HALL_OF_FAME (286) and MUS_VS_DEOXYS (339, DEOXYS's battle song). Each is a whole song; any length over 10 s is believable.
MAP_SONGS+=[267,278,286,339]
# Recipe 17 (1.3.2, row "the-teachy-tvs-song"): MUS_TEACHY_TV_MENU (346), the song of the Teachy TV's list of lessons (teachy_tv.c; teachy_tv.rs). Its own length (below).
MAP_SONGS+=[346]
# Recipe 8's scene songs include jingles shorter than a map's loop (MUS_JIGGLYPUFF is a few seconds): any length over a
# second is believable for them; 10 s stopped Setup's music on the player's own file (0.11.0). script_songs.py reads the
# MAP_SONGS lines above as written, so they stay plain lists.
# The intro film (D-1662): MUS_GAME_FREAK (321, the star's jingle) and MUS_INTRO_FIGHT (277); neither has a repeat mark, and each plays once.
MAP_SONGS+=[321,277]
PLAYS_ONCE={321,277}
SCENE_SONGS={272,276,302,305,315,316,342,282,346,321}
SONGS+=[(n,f'song-{n}',None,1 if n in SCENE_SONGS else 10) for n in MAP_SONGS]
for index,name,symbol,shortest in SONGS:
    if symbol is not None:
        pointer=symbols[symbol]
        assert struct.unpack_from('<I',rom,SONG_TABLE+index*8)[0]==pointer
    pak,kind=extract_songs(rom,[index],SONG_TABLE);assert kind==FMT_MP2K
    # MU-15 (BL-3051): the opening once, then the repeating stretch for as long as the theme plays. The song
    # is rendered twice through; repeat_start..repeat_end (frames) is the second pass, which music.rs repeats.
    once,twice=end_frame(pak,1),end_frame(pak,2)
    path=out/(name+'.wav');loop_path=out/(name+'.loop.json')
    if once is None or twice is None or twice-once<2*MP2K_SAMPLE_RATE:
        # A song that ends on its own: rendered whole, played over as before.
        twice=end_frame(pak,0) or CAP;once=None
    pcm=music_patch.with_gain(render(pak,twice))  # FireRed's full-scale mix: one gain for every song, before the loop blend
    if once is not None:
        # FireRed's sound keeps every note's own phase running across the repeat, so no two passes are the
        # same samples and jumping from the second pass's end to its start would click. What follows the
        # first pass's end without a click is the second pass's start: so the second pass's last frames are
        # blended into the first pass's last frames, and the jump lands on the sample that always came next.
        a=array.array('h',pcm)
        for i in range(FADE):
            t=(i+1)/FADE
            for c in (0,1):
                at,of=2*(twice-FADE+i)+c,2*(once-FADE+i)+c
                a[at]=round(a[at]*(1-t)+a[of]*t)
        assert a[2*twice-2:2*twice]==a[2*once-2:2*once]
        pcm=a.tobytes()
    with wave.open(str(path),'wb') as w:
        w.setnchannels(2);w.setsampwidth(2);w.setframerate(MP2K_SAMPLE_RATE);w.writeframes(pcm)
    seconds=twice/MP2K_SAMPLE_RATE
    if once is not None:
        # The two passes hold the same music, never the same samples: they must be about as loud.
        first,second=level(a,max(0,2*once-twice),once),level(a,once,twice)
        assert second>50 and 0.5<first/second<2,(name,'the second pass is not the first again',first,second)
        loop_path.write_text(json.dumps({'repeat_start':once,'repeat_end':twice,'sample_rate':MP2K_SAMPLE_RATE}))
    elif index in PLAYS_ONCE:
        loop_path.write_text(json.dumps({'once':True}))
    elif loop_path.exists():
        loop_path.unlink()
    with wave.open(str(path),'rb') as w:
        assert w.getnchannels()==2 and w.getsampwidth()==2
        pcm=array.array('h',w.readframes(w.getnframes()));peak=max(abs(v) for v in pcm)
        assert seconds>shortest and peak>100
        provenance['songs'][name]={'song_id':index,'seconds':seconds,'repeat':None if once is None else [once,twice],'sample_rate':w.getframerate(),'peak':peak,'sha256':hashlib.sha256(path.read_bytes()).hexdigest()}
    print(name,round(seconds,2),'seconds; non-silent stereo WAV rendered')
# BL-3157: the songs are rendered from the player's own file, so the record is untracked (no tracked provenance file).
(ROOT/'data/rom-check-music.json').write_text(json.dumps(provenance,indent=2))
