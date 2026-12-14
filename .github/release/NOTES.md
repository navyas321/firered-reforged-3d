## FireRed Reforged 3D for Windows

Pokémon FireRed, remade from scratch as a 3D game for your PC.

**Install:** download **FireRed-Reforged-3D-Setup.exe** below and open it. Setup walks you through it: choose a folder, point it at your own copies of the games if you have them (none are included), and click **Install**, then **Play now**.

If Windows says *Windows protected your PC*, click **More info**, then **Run anyway**. The file isn't signed with a paid certificate, which is why Windows asks.

### What's new in 0.20.4: no more stairs that trap you, two crashes fixed, and much faster updates

- Stairs: coming down the stairs from the S.S. Anne captain's office, and down to Pokemon Tower 2F and 5F, you can walk off the landing again. The only cell beside it used to send you straight back up the stairs, so you could not leave the ship after getting HM01.
- Stairs inside: 58 stairs in 31 rooms (the S.S. Anne, Pokemon Tower, Silph Co., the Celadon Condominiums and others) are drawn whole on their own cells again, mostly with the room's own flight, instead of a borrowed staircase squeezed to half its size.
- Back doors: Celadon Mansion's back door, the back doors of Cerulean's two houses and Fuchsia's house 2, the Power Plant's side door, Route 16's lower gate, the gate at the foot of Route 23 and the Safari Zone centre's way out no longer have a stand-in house standing round you. Each is the building's own door, or an open path where no building fits; Route 23 has one gate and a cave mouth at each of Victory Road's two ways in.
- Crash fixed: with CAMERA WITH THE MOUSE OR STICK turned off, the game crashed on the first frame of the field (since 0.20.0). On a controller, B closes the BOXES again, and B in the BAG that GIVE opens from the PC's BOXES goes back instead of giving the item.
- Crash fixed: when the display held a frame for over a second (just after the screen came back on, or with the graphics card busy), the game lost its graphics device and closed. It now skips that frame and carries on.
- Warps: a warp a script sends you through (leaving the S.S. ANNE, for one) goes dark from its own frame, so you no longer see a frame of the new place, or of nothing, before the fade.
- Cerulean: Team Rocket's hole is in the back wall of the house they burgled, which had a solid wall there, and the house next door has its plain back door again instead of rubble.
- Rooms: 110 cells in 14 rooms (the Celadon Gym's trees, the reception counters of Silph Co. 1F and the Department Store 1F and others) looked like open floor but could not be walked on; they now show what blocks them. Phones stand on their tables in Silph Co. 9F, the Celadon Condominiums and the Department Store, and pieces that sat sunk into the floor stand on it.
- Stutter: the first time a Let's Go model comes into view, its textures no longer each read the model's whole file again, which could hold up the game for a moment as new places came into view.
- Setup: an update now builds again only the rooms the new version changes and keeps every other room as it is, so an update that changes a few rooms no longer rebuilds all 252 (that was most of an update's hour).
- Setup: an update builds a neighbouring map again only when something it reads from a changed map changed (0.20.3's update would have built 3 maps instead of 34), and a heavy step that runs alone may use more memory.
- Tests and tools only, nothing a player sees: the play test walks the hideout and gyms the way FireRed's maps lead (it takes the item ball that blocks the way, finds the spot to talk from again, waits for a cut to finish before it walks to the next tree, and its start team can learn the HM the next leg gets); its slowdown watcher files only the game's own slow frames, and the game writes its log from a thread of its own so a slow disk no longer holds up a frame; Python files are stored with one kind of line end.

**Updating:** open the new setup and click **Update**. Setup brings your Let's Go pieces up to date. Your saves and settings are kept.
