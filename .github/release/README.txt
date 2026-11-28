FireRed Reforged 3D - Windows build
===================================

PLAY
  Unzip the download, open the FireRed-Reforged-3D folder and double-click
  "FireRed Native 3D Prototype.exe".
  Windows may show a SmartScreen warning because the build is not code-signed:
  choose "More info", then "Run anyway".
  The game opens in a window; press F11 (or Alt+Enter) for borderless fullscreen.
  The 3D scene renders at 1080p, or at your screen's resolution in fullscreen (up to 4K).
  Needs 64-bit Windows 10 or 11 and a graphics card with DirectX 12 or Vulkan.

CONTROLS            keyboard / mouse                      controller
  Move              WASD or arrow keys                    left stick or D-pad
  Interact          Space or Enter                        A
  Run               hold Shift                            hold B
  Camera            mouse (click to capture, Esc frees),  right stick, LB / RB
                    Q / E to orbit
  Settings          Tab or F1                             Menu (Start)
  Fullscreen        F11 or Alt+Enter (F in Settings)      in Settings: select Fullscreen, A
  Rival battle      B                                     Y
  Battle moves      1 - 4                                 A / B / X / Y
  Poke Ball / Run   C / 5                                 LB / RB
  Leave a battle    Esc                                   View (Back), or A once it is over
  On-screen prompts switch to controller buttons as soon as you use a controller,
  and back to keys when you use the keyboard or mouse.

WHAT IS IN THIS DOWNLOAD
  The game, its runtime libraries, and map, script and tile-texture data generated from the
  public pret/pokefirered decompilation. It contains no ROM, BIOS, Let's Go or other game files.
  On its own you get the FireRed maps with simple 3D characters, no battle sprites and no music.

ADD YOUR OWN GAME FILES (optional)
  Battle sprites and music come from your own Pokemon FireRed ROM (USA v1.0 or Rev 1), and the
  Let's Go models, scenery and battle arenas from your own Let's Go RomFS. The importers run from
  the source repository; see "Use your own game files" in the README on GitHub. Copy the folders
  they produce into the "assets" folder next to the exe.

FILES
  config.ini         settings, including fullscreen (also changed in-game from the Settings screen)
  native-state.json  your save, when "Native save/load" is on in Settings
