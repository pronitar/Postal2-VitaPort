**English** · [Русский](README.ru.md)

# POSTAL 2 on PS Vita

**Unofficial homebrew port · Development in progress**

<p align="center">
  <img src="docs/media/vita-icon.png" alt="PS Vita port icon" width="72"><br>
  <img src="docs/media/vita-startup.png" alt="PS Vita port startup screen" width="680">
</p>

This project brings POSTAL 2 to PlayStation Vita using the open-source Rust engine reimplementation [P2Reimplemented](https://github.com/p2HookedDev/Postal-2-Reimplemented) as its starting point. The goal is to make the PC game playable on the handheld using data from your own copy.

## What works today

- Development builds can start the game, load maps and saves, and run in-game scenarios used to test combat and scripted events.
- The port has Vita controls, a radar and HUD adapted for the handheld, and English and Russian labels for port-specific menu options.
- We test frame pacing, rendering and game logic in repeatable scenarios. The documented **9.4 DEV** build was tested in **Vita3K on PC**. The last confirmed installation on a **physical PS Vita** was **8.7 DEV**.

Full campaign compatibility is still being verified. This page documents the port’s progress. The experimental builds described here were tested separately from this repository.

## What we’re working toward

- Improve frame pacing during busy scenes, combat and map transitions on real hardware.
- Verify campaign progression, save and load behavior, and compatibility across maps.
- Refine the Vita controls, menus and HUD, and prepare a documented setup for a public build.

Stable 60 FPS on physical hardware is a development goal. Emulator results do not establish console performance.

## Game files and upstream

You’ll need your own PC copy of POSTAL 2. Game data is not included in this repository. For the original desktop engine, build instructions and upstream credits, see [P2Reimplemented](https://github.com/p2HookedDev/Postal-2-Reimplemented).

The engine source is licensed under [GPL-3.0-or-later](LICENSE). POSTAL 2 and its game content belong to their respective rights holders. This is an unofficial fan project.
