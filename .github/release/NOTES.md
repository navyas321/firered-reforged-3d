## FireRed Reforged 3D for Windows

Pokémon FireRed, remade from scratch as a 3D game for your PC.

**Install:** download **FireRed-Reforged-3D-Setup.exe** below and open it. Setup walks you through it: choose a folder, point it at your own copies of the games if you have them (none are included), and click **Install**, then **Play now**.

If Windows says *Windows protected your PC*, click **More info**, then **Run anyway**. The file isn't signed with a paid certificate, which is why Windows asks.

### What's new in 0.19.2

- Test only: a battle-looks check says which frame stalled and what the PC was doing
- Fly spots are FireRed's heal spots, the bicycle rides at FireRed's pace, and flight ends on the game's own answer.
- Pokemon beyond the original 151 get their own 3D models imported from Brilliant Diamond (268 models) instead of FireRed's flat picture
- Every item in the bag shows its own picture, and the Poke Balls are drawn from their Let's Go models
- Text speed option: text prints at SLOW, MID, FAST or INSTANT, and a press only speeds a page up.
- The POKeDEX's AREA page shows where each Pokemon lives on FireRed's own area map
- Mt. Moon and Cerulean Cave ladders stand on their own warp cells.
- Crossing a map edge no longer stutters.
- A play-test run whose graphics device was lost is never counted as a pass or a game bug; it names the loss with the game's memory numbers
- The field import uses less memory, and a broken model number stops the import with its name
- The world census reads each map's triangles only while measuring it, so it peaks at 1.8 GB instead of 6.5 GB
- The Sevii Island rooms are built by the game's rule instead of a hand list.
- Silph Co. and other stairs go up or down the way FireRed's own stair warps lead.
- The postgame play test now wakes Deoxys on Birth Island by touching the stones the way the game does.
- Tools only: building the game data reads the reference checkouts in place, using less disk and time
- Buying from a shop with a full bag is refused and charges nothing
- Test only: the text chain tests no longer fail at random on CI
- The playtest tour no longer crashes on a map whose census is empty, so it can cover every map.
- CI only: slow tests run on pushes to main and the line only, and the workflows have plain names
- Test only: test pictures that show ground drawn in the sky now fail, naming the map and the part
- On Routes 19 and 21 you come in surfing under both presets; Seafoam B3F/B4F water still brings you in on foot
- Setup no longer stops at the Celadon Department Store 3F: a counter the game leaves out needs no corner bar.
- Nothing a player sees: the build check runs fewer duplicate jobs on pushes to the line.

**Updating:** open the new setup and click **Update**. Setup brings your Let's Go pieces up to date. Your saves and settings are kept.
