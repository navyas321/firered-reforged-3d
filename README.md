# FireRed Reforged 3D

**Pokémon FireRed, rebuilt as a 3D game for Windows.** Explore Pallet Town, Route 1 and Viridian City in 3D with the look of Pokémon: Let's Go, using a controller or keyboard and mouse, in a window or fullscreen.

[![Latest release](https://img.shields.io/github/v/release/navyas321/firered-reforged-3d?label=download)](https://github.com/navyas321/firered-reforged-3d/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-blue)

![Pallet Town in FireRed Reforged 3D](docs/screenshots/reforged-pallet.jpg)

> [!IMPORTANT]
> **This is a work in progress.** You can explore Pallet Town, Route 1 and Viridian City, choose a starter, catch wild Pokémon and build a team, battle your rival, and heal at Pokémon Centers. The rest of the story isn't playable yet.
>
> **No game files are included.** To get the battle sprites, the music and the Let's Go look, setup uses your own copies of the games. Please don't ask for game files or share them.

## What makes this version different

- **One-file setup.** Download one file and open it. A first-time setup screen, like the ones Switch emulators use, lets you point it at your own game files with **Browse** buttons and does the rest.
- **Controller support.** Xbox and PlayStation controllers work without any setup, and every on-screen prompt shows the button on the controller you are holding.
- **Fullscreen and sharp graphics.** Switch to borderless fullscreen with one key, and the 3D world is drawn at 1080p, or at your screen's own resolution (up to 4K) in fullscreen.
- **A team that fights together.** Switch Pokémon in battle, choose who goes in when one faints, share the experience and watch them level up. The Team screen shows your six and changes their order.
- **Wild Pokémon you can see.** In the tall grass of Routes 1 to 4, Route 22 and Viridian Forest, wild Pokémon walk around; walk into one to battle it. To play with FireRed's hidden encounters instead, turn off *Wild Pokemon walk around* in Settings.
- **Battle music** from your own FireRed file, and a game speed of 1x, 2x or 4x for walking around.
- **Hide the text box** with one key for clean screenshots. It comes back by itself whenever someone talks to you.
- **The Let's Go look in one step.** Characters, scenery and battle arenas come from your own copy of Pokémon: Let's Go.
- **Both FireRed (USA) cartridge versions work:** the original release and the later Rev 1.

| | |
|---|---|
| ![Route 1](docs/screenshots/reforged-route1.jpg) | ![Rival battle](docs/screenshots/reforged-battle.jpg) |
| ![Controller prompts](docs/screenshots/reforged-controller.jpg) | ![Setup: your game files](docs/screenshots/reforged-setup-files.jpg) |

## Install

1. Download **FireRed-Reforged-3D-Setup.exe** from the [latest release](https://github.com/navyas321/firered-reforged-3d/releases/latest).
2. Open it. If Windows says *Windows protected your PC*, click **More info**, then **Run anyway**. (The file isn't signed with a paid certificate, which is why Windows asks.)
3. Click **Next**, keep the suggested folder (or choose another one), and click **Next** again.
4. On **Your game files**, click **Browse…** next to each game you own. All of them are optional; see [Your game files](#your-game-files) below.
5. Click **Install**. It takes under a minute, or a few minutes if you added Let's Go.
6. Click **Play now**. Next time, start the game from the Start menu or the desktop shortcut.

- **Add or change game files later:** open **FireRed Reforged 3D Setup** from the Start menu.
- **Update:** download the newer setup and open it. Your save, settings and added files stay.
- **Uninstall:** Windows Settings → Apps → Installed apps → FireRed Reforged 3D → Uninstall. Setup asks whether to keep your save.

![Setup: welcome](docs/screenshots/reforged-setup-welcome.jpg)

## Your game files

Setup only reads these files.

| Choose | What it is | What it adds |
|---|---|---|
| **Pokémon FireRed** (.gba) | A copy of your own FireRed cartridge, USA version (original or Rev 1) | Battle sprites and music |
| **Pokémon: Let's Go game** (.nsp) | Your own copy of Let's Go, Pikachu! or Let's Go, Eevee!, copied from your Switch | 3D characters, scenery and battle arenas |
| **Let's Go update** (.nsp) | The game's update 1.0.2 (v131072), copied the same way | Recommended: the version setup was tested with. Other versions may work too |
| **Keys** (prod.keys) | The keys file from your own Switch, the same file Switch emulators ask for | Needed to open the Let's Go files |

Without any of them you can still play: the towns and routes show with simpler 3D characters and textures, without battle sprites or music.

You do not need Pokémon Colosseum, Pokémon XD or Pokémon Stadium 2. Setup does not use them. They are only for Pokémon beyond the first 151, which the game does not have yet.

## Controls

| Action | Keyboard and mouse | Controller |
|---|---|---|
| Move | W A S D or the arrow keys | Left stick or D-pad |
| Talk, interact, continue | Space or Enter | A |
| Run | Hold Shift | Hold B |
| Look around | Mouse (click the game first; Esc frees the mouse), Q / E | Right stick, LB / RB |
| Settings | Tab | Menu |
| Team: see your Pokémon, change their order | T | X |
| Game speed 1x / 2x / 4x | Z | Hold L3 (press the left stick in) |
| Fullscreen on or off | F12 (or F11, or Alt+Enter) | Hold View |
| Hide or show the text box | F1 | Tap View |
| Choose a starter | 1 / 2 / 3 | X / Y / B |
| Yes / No | 1 / 2 | A / B |
| Rival battle | B | Y |
| Battle moves | 1 to 4 | A / B / X / Y |
| Throw a Poké Ball / Run away | C / 5 | LB / RB |
| Switch Pokémon | 6 | RT |
| Leave a battle | Esc | View, or A once it's over |

On a PlayStation controller, Cross, Circle, Square and Triangle stand for A, B, X and Y, L1 and R1 for LB and RB, Create for View and Options for Menu. The game shows the right names for the controller you use.

## Questions

**Do I need the original games?**
No. Without them the game uses simpler characters and has no battle sprites or music. Your own copies add those.

**Which files work?**
Pokémon FireRed, USA version (original or Rev 1), as a .gba file. Pokémon: Let's Go, Pikachu! or Eevee! as .nsp files, ideally with update 1.0.2 (v131072), plus the keys file from the same Switch. Cartridge copies in .xci format don't work yet.

**Does it download anything or send my files anywhere?**
No. Setup and the game work entirely offline on your PC.

**How do I keep my progress?**
Save whenever you like: press F5 while exploring, or open Settings (Tab, or Menu on a controller) and choose **Save**. When the game starts, it continues from your save.
If the game closes before you save, it keeps a recovery point from your last battle, heal or map change. Next time it asks whether to continue from there or go back to your save.

**I updated, and most Pokémon still show as a tuft of grass.**
Your Let's Go files were added by an older version. Open **FireRed Reforged 3D Setup** from the Start menu and click **Add or change game files**: it says *Added by an older version. Choose your files again to get all 151 Pokémon.* Choose your Let's Go files and keys again and click **Add files**.

**How do I go fullscreen?**
Press F12 (or hold View on a controller). If Steam takes F12 for screenshots, use F11 instead. The game remembers your choice. You can also tick *Play in fullscreen* at the end of setup.

**My controller's buttons act twice, or the game leaves fullscreen when I press Menu.**
Steam is also sending your controller to the game as a keyboard (its desktop layout, used for programs that aren't Steam games), so each button arrives twice, and Menu with RB held becomes Alt+Tab. Turn off Steam's desktop controller layout (Steam > Settings > Controller), or start the game from Steam with Steam Input turned off for it.

**I'm stuck and can't move.**
Open Settings and choose **I'm stuck** (U): you go back to the last Pokémon Center you used, or home, at no cost.

**I updated, but there's no battle music and Charmander's flame is missing.**
Battle music and the fixed Let's Go models are made from your own files during setup, so an older import doesn't have them. Open setup, click **Add or change game files**, choose your FireRed and Let's Go files again, and click **Add files**.

**What doesn't work yet?**
The story after the first rival battle. You have the five Poké Balls from the start and no way to get more. Pokémon Centers and Mom don't heal yet: your team is healed only after you lose a battle. Only your first healthy Pokémon fights, and if it faints you lose the battle even when others could still fight. Your Pokémon don't grow past level 6, and past Route 4 some wild Pokémon know moves the battles can't run yet. Only Bulbasaur, Charmander, Squirtle, Pidgey and Rattata have Let's Go models; other wild Pokémon show as a shaking tuft of grass. Some building interiors and townspeople still use simple stand-in models. These are being worked on.

## Credits and legal

FireRed Reforged 3D builds on:

- [pret/pokefirered](https://github.com/pret/pokefirered): the FireRed decompilation the game data is generated from
- [mstan/gbarecomp](https://github.com/mstan/gbarecomp), [FireRedLeafGreenRecomp](https://github.com/mstan/FireRedLeafGreenRecomp) and [mstan/recomp-ui](https://github.com/mstan/recomp-ui)
- [Bevy](https://bevyengine.org/), the game engine, and [egui](https://github.com/emilk/egui), used for the setup window
- [gba-audio-tools](https://github.com/mudassarzahid/gba-audio-tools) for the music and [hactool](https://github.com/SciresM/hactool) for opening the Let's Go files you choose

This is an unofficial fan project and is not for sale. Pokémon is © Nintendo / Creatures Inc. / Game Freak / The Pokémon Company. This project is not affiliated with or endorsed by them. No copyrighted game files are included; screenshots are shown for documentation only.

`FireRedLeafGreenRecomp/`, `gbarecomp/` and `recomp-ui/` keep their own licence (PolyForm Noncommercial 1.0.0, see their `LICENSE` files), and `deps/` keep their own licences. FireRed Reforged 3D's additions are offered under the same non-commercial terms as the code they build on. Downloads contain no ROM, BIOS or Let's Go files; they include map and tile data generated from the public pret/pokefirered decompilation.

For developers: building from source, the import tools and how releases are made are in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md), and the technical background of the projects in this repository is in [docs/PROJECTS.md](docs/PROJECTS.md).
