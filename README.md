**English** · [Русский](README.ru.md)

# POSTAL 2 Vita Port

**0.2.0 Public Beta**

<p align="center">
  <img src="docs/media/vita-icon.png" alt="POSTAL 2 Vita Port icon" width="72"><br>
  <img src="docs/media/vita-startup.png" alt="POSTAL 2 Vita Port startup screen" width="680">
</p>

An unofficial PlayStation Vita port of POSTAL 2 with controls and an interface adapted for the handheld. The public beta focuses on the main campaign.

## What changed since v0.1.3

Since v0.1.3, we’ve updated lighting and terrain, restored road markings and missing scenery, and fixed object behavior after explosions, several scripted events, and cutscene audio. We’ve also updated the save list and expanded the stick sensitivity range. Heavy fights can still cause frame-rate drops.

## Installation

You need a homebrew-enabled PS Vita, VitaShell, the **required CapUnlocker plugin**, your own PC copy of POSTAL 2. Allow about 7 GB of free space on `ux0:` for the extracted game data, plus a little extra for saves and settings. The recommended setup is **v5100 from Steam or GOG with xPatch 3.1**.

1. Install CapUnlocker and restart your PS Vita. [CapUnlocker instructions](https://github.com/GrapheneCt/CapUnlocker)
2. Download `postal2-vita-0.2.0-public.vpk` from [GitHub Release v0.2.0](https://github.com/pronitar/Postal2-VitaPort/releases/tag/v0.2.0) and install it through VitaShell.
3. Copy your game data to `ux0:data/POSTAL2Complete/`. Check that `ux0:data/POSTAL2Complete/System/Version.ini` exists.
4. Launch the port from LiveArea.

Game data is supplied by your PC copy. You can play in English or add Fulmen's Russian localization with either English or Russian voice acting.

## Importing PC saves

Copy `Save*.usa` files from the original **POSTAL 2 v5100** PC installation's `Save` folder into `ux0:data/POSTAL2Complete/Save/`. Back up your existing Vita saves first. Saves from POSTAL 2 with xPatch and without xPatch are incompatible. Use matching game files on PC and PS Vita, including the same xPatch version if installed.

See the [Vita source directory](vita/README.md) for build instructions.

## Beta status

The game can start a new playthrough and load saves. Full campaign playthroughs are still being verified, and busy scenes can cause frame-rate drops.

## Credits and license

- Running With Scissors — POSTAL 2. [Official website](https://runningwithscissors.com/)
- p2HookedDev — P2Reimplemented. [GitHub](https://github.com/p2HookedDev/Postal-2-Reimplemented)
- Mr Chrzan and Man Fixan Inc. — xPatch. [Author profile](https://www.moddb.com/members/pan-szatan) · [Project on ModDB](https://www.moddb.com/mods/postal2-unofficial-patch)
- Fulmen — Russian localization. [Steam guide](https://steamcommunity.com/sharedfiles/filedetails/?id=3219013162)
- GrapheneCt — CapUnlocker. [GitHub](https://github.com/GrapheneCt/CapUnlocker)
- Developer tools and libraries. [VitaSDK](https://vitasdk.org/) · [vita2d](https://github.com/xerpi/libvita2d) · [Lewton](https://github.com/RustAudio/lewton)

The engine source is licensed under [GPL-3.0-or-later](LICENSE). POSTAL 2 and its game content belong to their respective rights holders.
