<p align="center">
  <img src="docs/icon.png" width="96" height="96" alt="NierTrainer">
</p>

<h1 align="center">NierTrainer</h1>

<p align="center">
  Standalone Windows trainer and save editor for <strong>NieR:Automata</strong> (Steam).<br>
  <a href="README.ru.md">Русская версия</a>
</p>

## Why this exists

Most existing public trainers and Cheat Engine tables for NieR:Automata stopped working after the Steam update and were never updated for the current executable. NierTrainer is rewritten from scratch in Rust + `wry` (WebView2) with signature scanning, verified offsets and code caves for both `NieRAutomata.exe` and `NieRAutomataCompat.exe`, and an interface styled after the in-game YoRHa pause menu.

## What it does

- **Combat**: Godmode, One-hit kill, Damage multiplier (`×1`–`×10`), Kill everything around, No pod cooldown, Infinite consumables, Endless buffs, Infinite A2 Berserk, Instant heal.
- **Movement & Flight**: Infinite double jump, Infinite air dash, No collision, Free fly / hover (`Space`/`LCtrl`, configurable speed), Keep slow walk, Time scale (`0.1×`–`5.0×`).
- **World, Story & Arenas**: Save anywhere, System menu anywhere, Fast drown recovery, No Pascal AI, Kill wave, Auto-skip arena trials, direct arena reception warps.
- **Teleports**: Built-in locations, arenas, speedrun warp sets, 2 quick hotkey slots (`P1`/`P2`), direct XYZ warp, and persistent custom waypoints.
- **Inventory & Save Editor**: Works both live on a running game and offline on local `SlotData_*.dat` files. Edit level, G, recovery items, buffs, materials, weapons (unlock & Lv 1–4), plug-in chips (craft, lower cost to diamond minimum, expand storage to 128), pod levels & programs, and cosmetics. Story/key items and duplicate OS chips require confirmation with one-click save backup.
- **Saves & Backups**: Inspect local slots, create manual backups, restore or delete backups. Automatic backup is created before every restore or edit (up to 20 kept in `%APPDATA%\NierTrainer\save_backups`).
- **Quality of life**: Global hotkeys (rebindable, conflict detection), `Insert` overlay toggle, `Ctrl+K` command palette, instant EN/RU switch, live UI scale (`90%`–`130%`), optional game crash minidumps, and built-in GitHub auto-updater with SHA-256 verification.

## Screenshots

| Controls | Inventory & Chips |
|---|---|
| ![Controls](docs/screenshots/en-controls.png) | ![Inventory](docs/screenshots/en-chips.png) |

| Teleports | Settings |
|---|---|
| ![Teleports](docs/screenshots/en-teleports.png) | ![Settings](docs/screenshots/en-settings.png) |

## Usage

1. Download `NierTrainer.exe` from [Releases](https://github.com/copypastedusername/NierTrainer/releases).
2. Run `NierTrainer.exe` (requests administrator rights to read/write game memory; if Microsoft Edge WebView2 Runtime is missing, it is downloaded and installed silently from Microsoft automatically).
3. Launch **NieR:Automata** and load a save, or edit local saves offline in the **Saves** tab.
4. All active patches and hooks are cleanly restored on exit (`Unload` / closing the window).

## Building from source

Requires Rust (`cargo`) and MSVC build tools on Windows:

```bat
build.bat
```

Output: `build\NierTrainer.exe`.

Run unit tests (no admin required):

```bat
cargo test --lib --features no-admin
```

## License

[PolyForm Noncommercial 1.0.0](LICENSE). Third-party libraries and embedded fonts are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
