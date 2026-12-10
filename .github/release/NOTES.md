## FireRed Reforged 3D for Windows

Pokémon FireRed, remade from scratch as a 3D game for your PC.

**Install:** download **FireRed-Reforged-3D-Setup.exe** below and open it. Setup walks you through it: choose a folder, point it at your own copies of the games if you have them (none are included), and click **Install**, then **Play now**.

If Windows says *Windows protected your PC*, click **More info**, then **Run anyway**. The file isn't signed with a paid certificate, which is why Windows asks.

### What's new in 0.20.0: Many places in Kanto look right now, and an update imports only the maps that changed

This release fixes how many places look, among them the S.S. Anne's deck, Pewter City's arrival view, Route 18's water and several rooms and doors. An update that changes a few maps now imports only those maps again, not every map. The automatic story test has played three of the twenty Kanto legs on this version; playing the whole story to the credits is the headline of the next release. The list below is everything that changed since 0.19.4.

- Rooms: counters in the Celadon store, the Route 11 and 12 gates, the Underground Path entrances and the Trainer Tower lobby stand where FireRed's own counter tiles are.
- Koga's Gym: the maze's walls are invisible again, as in FireRed: they block you but are not drawn, so the puzzle is no longer shown.
- Room walls repeat their patterns at the right height, measured from each wall itself
- CI only: the game's shaders are compiled in CI as the game compiles them, on every release build and on any change that touches a shader or a Cargo file, so a broken shader is caught before a release. Nothing a player sees.
- Town Map: the FLY screen shows the Sevii Islands pages and flies you to each island's heal spot.
- A message shown twice in a row now prints again from its first letter instead of passing on one press.
- Town Map: the screen follows FireRed: your icon sits where you stand, and the switch button shows only on the map it belongs to.
- Setup: its log now shows the importer's progress lines as they come, each with its seconds, so a slow import looks different from a stuck one.
- Tools only: a build started from a builder's shell makes the same game data folder as every other build. Nothing a player sees.
- Tests only: the Cinnabar Gym's gates are tested against FireRed's own quiz scripts (a right answer or a beaten quiz trainer opens that door, an answered quiz stays open, all six open once Blaine is beaten). Nothing a player sees.
- Route ledges draw their face on both sides of the jump edge, read from FireRed's ledge cells.
- The Lorelei, Bruno and Agatha rooms and the S.S. Anne corridor show their door at the way in, with the mat inside the room.
- In the old man's catching lesson, the bag's question fits its message box, its keys show in the hint pill, and the bag's buttons sit above the bar.
- Route 18 no longer lists a water file with no pieces left, so the map tour stops failing there.
- The Sea Cottage's machine pods and the Route 11 binoculars are drawn whole
- Test tool: the hidden battle-look run now saves every picture it is asked for, one a frame, before it ends (it had saved 1 of 12).
- Test tool: story pictures wait until a script's fade and a legendary battle's opening black have lifted, so none is taken dark. Nothing a player sees.
- A building in Saffron City and the road gates stand on the doorway FireRed has, the same in every import.
- Test tool: the ride smoke demands the exact step lengths from FireRed's movement table (8 ticks surfing, 6 on the bicycle), not a range. Nothing a player sees.
- Play-test runs: a run that places the player on a map now counts as a warp and reloads the map's people, so nobody stands inside the player; landing from flight is not a warp. Also fixed: a script warp onto the same map loaded the map twice.
- Test tool: the ride smoke no longer fails a run only for being slow, and a hung run now shows which step it is on. Nothing a player sees.
- Test tool: the play-test tools no longer give up on a busy table or exe-copy lock after a fixed time; a holder that dies still frees the lock. The pause between two game starts stays: it protects memory. Nothing a player sees.
- Test tool: the play-test probe's clock starts when the game shows its first sign of life, so a slow start no longer reads as a hang. Nothing a player sees.
- Test tool: a ride smoke step that runs out of time now fails by name, and no smoke can pass having checked nothing. Nothing a player sees.
- Caves: a ladder that is moved onto its warp now takes its floor opening with it, so no cave ladder stands on plain floor.
- Rocket Hideout B1F's stairs are drawn going the way they lead: up to the Game Corner, down to B2F
- The S.S. Anne's deck tables, crates and barrels are their own pieces, placed on their FireRed cells.
- Cave ladders now stand exactly on the spot that takes you up or down.
- Nothing a player sees changes: the game is now built from two packages (first step of the split that will make builds and tests faster).
- Importer: a failed import run can no longer leave the Let's Go roots table half written: it is written whole at the end of a good step. Nothing a player sees.
- An update that changes a few maps now re-imports only those maps, not every map.
- Sevii story: the METEORITE beat now comes after the rescue, as in FireRed's own scripts.
- Team screens: the HP bar no longer shows a stale value after healing, the judge's hexagon shows the IVs its words describe, and a stray SIGN tag is gone.
- Six rooms (the S.S. Anne kitchen, the four Safari Zone rest houses, Copycat's house) keep the furniture Let's Go draws there.
- Ledge ends (Route 1 and elsewhere) no longer flip between the grass and the cliff picture inside one cell.
- After you swap two Pokemon, the main menu shows each name with its own Pokemon's picture.
- The cloud over a closed-sky map is laid in an even grid inside the map's edge, so puffs no longer pile up on a far edge.
- In the player's room in Pallet Town the PC and its desk now draw together; before, the PC was left out.
- Loading a save into an outdoor map could come up without its trees and houses (Viridian Forest drawn bare); the game now waits for the map's scenery and always draws it.
- Where two maps meet, the map that holds a cell draws its ground and both sides meet at the edge (Pewter and Route 2, Cerulean and Route 24, Saffron and Route 7, Lavender and Route 12).
- Celadon's fountain basin can no longer be walked into from outside its rim.
- The Cerulean Gym pool shows as real water instead of black.
- The Cinnabar Gym's long ledge no longer shows a black gap at its foot once the Gym is built.
- In Oak's lab the blue sky no longer shows above the walls while the rival battle's rings play.
- A white-out with a missing respawn map now stops with a named error instead of waking the player at home
- Vermilion's quay paving runs whole along the water, without jagged dirt gaps
- Birth Island and the Sevii Islands' piers no longer have floating roofs and window frames over the water
- The S.S. Anne's cabin doors are real doors, not flat slabs of light, and a mat lies only where a door leads somewhere
- RED stands close enough to his Pokemon to stay in view in every battle, and the battle camera moves gently around the field
- The S.S. Anne 1F corridor's staircase is one whole flight from the floor to the wall
- The trainer-battle intro panel fills the whole screen at any window shape: no more blue bars at the sides
- Room exits glow with the light outside instead of showing a solid panel
- OAK's "a battle is won by reducing your opponent's HP to zero" line appears only in the first rival battle, not in every battle
- The party card's field-move button now reads FIELD instead of HM
- People hidden behind a battle are hidden whole: no pair of shoes is left standing in Oak's Lab
- You can no longer walk on Pallet Town's pond, and every pond, river and shore shows one kind of water
- On OPTION, pressing Left or Right on I'M STUCK and the other one-press rows does nothing; only A runs them
- Route 6's dirt no longer flickers as the camera moves
- Modern: TOWN MAP is on the main menu once you have the map, and with HM02 and its badge you can fly from it; a Pokemon's card lists only field moves it knows
- OWNER D-1062 adds to #1033: (1) the game's tests (Build and test the game (release) and the quick 'Test the game') run only when game code changes (rust-prototype/src, app, app-base, tests, Cargo.*, build.rs, shaders, data the tests read); otherwise build.ps1 -Release -CI -NoTests where an exe is needed; (2) decide job sets busy=true when any OTHER Build run is queued (waiting for a runner) and compile-check is skipped then; (7) a push to next/** builds the game exe only when game files changed; (10) remove the four local smokes block from rust-prototype/tools/build.ps1. Tests of what_changed.py per case.
- OPTION shows DIAGONAL STEPS and SMOOTH MOVEMENT only when they change how you move
- Route 19 is drawn on Let's Go's own sea with its waves, not a flat blue sheet

**Updating:** open the new setup and click **Update**. Setup brings your Let's Go pieces up to date. Your saves and settings are kept.
