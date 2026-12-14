## FireRed Reforged 3D for Windows

Pokémon FireRed, remade from scratch as a 3D game for your PC.

**Install:** download **FireRed-Reforged-3D-Setup.exe** below and open it. Setup walks you through it: choose a folder, point it at your own copies of the games if you have them (none are included), and click **Install**, then **Play now**.

If Windows says *Windows protected your PC*, click **More info**, then **Run anyway**. The file isn't signed with a paid certificate, which is why Windows asks.

### What's new in 0.19.4

- Sevii harbours: the nine harbour rooms' piers and sea are laid as FireRed has them: rails and posts are walls, and the water under the pier's end is sea, not floor.
- Battle camera: RED never stands over a battler nor under the cards; in a double battle's versus shot the two foe trainers are drawn whole and the camera never sits nearer RED than designed.
- Camera: a Let's Go building is solid for the camera up to its roof, so the view no longer ends up inside one (Viridian Forest's gate, Pewter's south entry); leaves right at the lens are cleared, and a built room's back wall is cut away while the view turns.
- Diglett's Cave: both entrances have a way out again, and the player no longer starts inside the hiker or the old man.
- CI only: the build workflow is named Build (it was Tests on every change, releases on a tag) and the Cache Warmer follows it by that name. Nothing a player sees.
- Setup: a map's buildings no longer depend on which maps the same run made before it, and every map is made as a part of its own, so Setup makes the same world in any order. Nothing a player sees changes.
- Tools: the importers and their tests read the game's data from the folder CI names, so an old copy of the data in a work folder can no longer make a local check disagree with CI; nothing in the game changes.
- Tools: the table of room kinds is made from a names list kept in the repo, and a test regenerates it and compares; nothing in the game changes.
- Battles: a line's wait is counted in game frames, so text stays up the right time at any speed (a 120-frame wait had been run as 120 seconds).
- Controls guide: the controller drawing keeps its parts apart (the left stick no longer sits on the D-pad, Start no longer touches a button) and the label D-pad stays on one line.
- On start the window shows its loading cover in the first frame and builds the world from the second, and the start log names what takes the time; the long wait on a busy PC is not yet removed.
- Tests: the picture-chain test no longer fails now and then on a fast machine; it checks the one-level start before the chain is built. Nothing in the game changes.
- Memory: when an old model file is read again, its pictures are shrunk and moved to the graphics card again; they no longer stay full size in memory. No change in how anything looks.
- Tests: the Tanoby Key boulder room is now proven solvable by the game's own rules: all seven boulders can each be pushed onto their switch (32 pushes). Nothing in the game changes.
- Tools: the play-test tool no longer wipes its saved-pictures list when that list file is damaged; it stops and names the file. Nothing in the game changes.
- Text: with a game-speed hint, notice or error showing in the field text box, the page now types out letter by letter with the hint lines whole under it, so A speeds up the page as it should.
- Battle camera: a very large foe no longer makes the waiting camera swing fast; it holds still and only breathes in and out.
- Field: walking with a held key no longer skips a cell's trigger, wild encounter roll or step count on a frame that runs two game ticks.
- Tools: an import run asked for a few maps now makes only those maps; the Sevii maps are no longer added to it. Nothing a player sees changes.
- Field: walking free on a slope, a frame that only spends the held key is now counted, as it is on the grid, so the clock and the sky keep the same pace in both ways of walking.
- Setup's recipe list: each row is now its own file, joined into the same list Setup reads, so two changes no longer collide in one file. Nothing a player sees changes and nothing is imported again.
- Tools: the play-test tool records the exact commit a no-game check ran on and refuses to record a result from uncommitted files. Nothing in the game changes.
- Walking: a step onto a 0-height tile now sets your height to 0, as FireRed does.
- Setup: the Pokemon and trainer imports size their worker pools by the memory the workers really use, as the rooms import does; no hand-set figure. Nothing a player sees changes.
- Setup: when the Brilliant Diamond import fails on one kind of Pokemon, it now names that kind and leaves no half-written files behind.
- Tests: the boulder solver now also smashes rocks and cuts trees, and proves Mt. Ember's exterior and the way up to the Summit can be walked by the game's own rules. Nothing in the game changes.
- Tools: the Python tools read the game's battle, move and encounter data from the one data folder CI names; a stale copy in a work folder can no longer make them disagree. Nothing a player sees changes.
- Tests: the hidden field smoke runs count their frames only while nothing is loading, so they no longer time out on a loaded PC. Nothing a player sees changes.
- Item PC: the question is no longer typed out again each time you press an arrow to change the amount.
- Code only: the step-event code moves into one function so the tick loop can call it (part 1 of 2). Nothing a player sees changes.
- Tools: the Pokedex area pictures are made the same as before, with their red read from the picture itself (checked byte for byte on FireRed's own file). Nothing a player sees changes.
- Pressing A at a TV, a PC, a sign, a bookshelf and the other special tiles now starts what FireRed starts there, by the tile and the way you face (32 kinds, each tested).
- Tests: the text-speed check now prints a real field message through the game's own printer: a letter a frame under Modern, one every four frames under FireRed original. Nothing a player sees changes.
- Build only: the cave-exits recipe row gets its own file, so the joined recipe list checks clean again. Nothing a player sees changes.
- Tests: ten hidden menu test runs no longer count frames spent loading against their limits. Nothing a player sees changes.
- Data: the world data now carries each map's FireRed floor number, so stairs rooms can tell a way down from a way up. Nothing a player sees changes yet.
- At 4x game speed the walk runs at four times, and encounters and trigger cells still happen once, on the cell you reach
- Tests: the dense smoke's waits end on their own done or failed signal, with no 300-second limit. Nothing a player sees changes.
- Setup no longer stops at Route 17: the lane's two fence cells and bare ground cells are written to Setup's log and the import goes on to its end.
- Setup no longer stops at Saffron City: five buildings fitted differently from the record are written to Setup's log and the import goes on to its end.
- The game now tells you at every start when Setup never made FireRed's battle pictures, music or item pictures, instead of staying silent.
- Item PC: Withdrew and the no more room in the BAG line print at once, and the amount shows three digits, as in FireRed.
- The saved-the-game line now stays up for 60 game frames, as FireRed counts it, and does not count down while the box is still printing.

**Updating:** open the new setup and click **Update**. Setup brings your Let's Go pieces up to date. Your saves and settings are kept.
