## FireRed Reforged 3D for Windows

Pokémon FireRed, remade from scratch as a 3D game for your PC.

**Install:** download **FireRed-Reforged-3D-Setup.exe** below and open it. Setup walks you through it: choose a folder, point it at your own copies of the games if you have them (none are included), and click **Install**, then **Play now**.

If Windows says *Windows protected your PC*, click **More info**, then **Run anyway**. The file isn't signed with a paid certificate, which is why Windows asks.

### What's new in 0.19.3

- Cells the player cannot enter no longer look empty: each draws what FireRed draws there (a sign, a fence, stone, a bush or undergrowth).
- Braille signs show their dots, and the Dotted Hole door opens after CUT and gives the controls back.
- Every ledge you jump on Route 24 and 23 other maps follows one rule: the model's own step where its ground falls across the jump, else FireRed's half-tile drop with its cream lip and brown face.
- Route 2's four gates are drawn as Let's Go's own gate instead of a plain box, every outdoor building stands with the front of its walls on FireRed's front, and the ground meets each building.
- Test only: the build now fails if any line of the game says "closed for now" again.
- The Cycling Road (Route 17) is drawn on Let's Go's model fitted to FireRed's two rails, so the lanes line up with the cells you ride on and the fence stands where the rails are.
- The team-smoke step that waited a fixed ten frames after the button press now waits for the press itself, so the smoke no longer depends on how fast frames load.
- Test only: the test pictures of each place are taken when the place is fully drawn and the last picture is saved, not on a timer.
- The rest of Kanto's scenery (Route 21, Cinnabar, Seafoam, Cerulean Cave) is drawn from Let's Go's models.
- Every Pokemon kind and form has a look wherever it is shown (battle, follower, field, menus): its model when it has one, else its FireRed picture, and an Alolan form with no picture of its own shows its Kanto kind's.
- 59 more Kanto indoor rooms are built from Let's Go's own rooms by rule, among them Celadon's Gym, Restaurant and Prize Room, the Power Plant, more gyms and the Saffron gates; rooms the last release already built keep their pieces.
- Setup's room import holds each room's models and pictures to that room alone and sizes its workers by measured memory, so it no longer runs the PC out of memory.
- Setup now also imports Brilliant Diamond's Pokemon: all 235 kinds have a 3D model, and its seven extra Poke Ball models are drawn too.
- Misty's pool in the Cerulean Gym is drawn with Let's Go's own water, not a flat blue.
- Setup's battle-art import now stops with a named error when a worker dies, instead of hanging.
- The 40 caves that have no Let's Go model (Lost Cave, Navel Rock, the Mt. Ember caves and Icefall Cave) now show a ladder on each ladder cell and a cave mouth at each way out, where FireRed has them.
- When RED falls through a hole onto the water in the Seafoam Islands he lands on a Pokemon whose model can carry him, and cruise mode follows the map's type.
- Test only: Setup takes a --no-register flag, so a test or proof run no longer writes the Add/Remove Programs entry.
- Test code only: the Trainer Tower tests now wait on the game's own signals instead of fixed frame counts, so a slow machine no longer fails them by timing.
- In Saffron the tree that covered a walkable street cell is the one removed, not its neighbour, so the street there is clear.
- In Saffron, Silph Co. draws as the game's stand-in building for now (its own model stood on 16 walkable cells), and no other building covers a street cell except two cells by the Gym.
- Seafoam Islands, Cerulean Cave and Victory Road: the floors stand where Let's Go places them, and 11 ladders that sat away from their ladder cells now stand on them.
- Setup no longer fails at the item pictures: the script that reads them is now packed into Setup, and a test fails the build if any script Setup runs is missing from it.
- The cabin wall trim now compares wall heights exactly, with no 0.01 slack; nothing should look different to a player.
- Setup's log now shows how long each step of the areas stage takes for every map; nothing Setup makes changes.
- In free movement a ledge hop, slope ride, spin tile, water current and step from surf to land start moving in the frame they begin, as on the grid: a ledge hop takes 32 frames and a slope tile 4, one frame less than before.
- Let's Go's models are drawn again: houses, routes, caves, trees and people had been invisible since v0.19.1, with only their shadows on bare ground, because the field shader did not compile.
- Saved games that showed CAN'T BE READ load again: saves made before v0.17.5 that had visited the Cerulean Pokemon Center remembered two traders who have since moved to a house, and the game refused the whole save.

**Updating:** open the new setup and click **Update**. Setup brings your Let's Go pieces up to date. Your saves and settings are kept.
