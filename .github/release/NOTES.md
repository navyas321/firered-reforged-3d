## FireRed Reforged 3D for Windows

Pokémon FireRed, remade from scratch as a 3D game for your PC.

**Install:** download **FireRed-Reforged-3D-Setup.exe** below and open it. Setup walks you through it: choose a folder, point it at your own copies of the games if you have them (none are included), and click **Install**, then **Play now**.

If Windows says *Windows protected your PC*, click **More info**, then **Run anyway**. The file isn't signed with a paid certificate, which is why Windows asks.

### What's new in 0.20.2: Setup finishes the Let's Go step again, and builds the maps much faster

In 0.20.1, Setup stopped while building the battle arenas from Let's Go. Past that it would have stopped again at Cerulean City and at Route 17, so an install or an update with Let's Go files did not finish. This release fixes all three. Building the Let's Go maps is also much faster, and the files it makes take less space.

- Setup: building the battle arenas from Let's Go runs to the end again.
- Setup: Cerulean City no longer stops the Let's Go step. A tree on the edge it shares with Route 24 is now drawn whole by one of the two.
- Setup: Route 17 no longer stops the Let's Go step. Its trees are matched to their trunks from Let's Go's own model, before the cycling road is fitted to FireRed's lanes.
- Setup: a tree whose crown can't be matched to one trunk exactly now hangs from the nearest trunk, instead of stopping Setup.
- Setup: building the Let's Go maps is much faster (Viridian City, built alone: from 8.6 minutes to 3.3), and the map files are smaller.
- Setup: an update keeps your old Let's Go files until the new ones are in place, so a step that stops never leaves you with none.
- Setup: Brilliant Diamond files in a folder whose name has an accented letter no longer stop Setup.
- Setup: the check before an import names every Let's Go file it will read, and accepts Pikachu's or Eevee's files.
- Setup and the README now say an install with Let's Go takes an hour or more. They said a quarter of an hour.
- Battles: a move that changes the moves of the Pokémon that used it no longer stops the battle.
- Tests and tools only, nothing a player sees: the whole cargo test passes; the game's tests each keep their own Modern rules switch; a census of which Pokémon each version can reach; the story test's fixes.

**Updating:** open the new setup and click **Update**. Setup brings your Let's Go pieces up to date. Your saves and settings are kept.
