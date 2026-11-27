<p align="center"><img src="docs/social.png" alt="NierTrainer" width="720"></p>

# NierTrainer

A standalone trainer for **NieR:Automata** (PC, Steam). One small exe with its own window — no Cheat Engine,
nothing injected into the game: it reads and patches memory from outside and puts every byte back when you
close it.

**English** · [Русский](README.ru.md)

![Combat tab](docs/screenshots/en-combat.png)

## Features

| | Feature | Default key |
|---|---|---|
| Combat | Godmode — the game never lowers your HP | F5 |
| | One-hit kill — any hit finishes the enemy | F3 |
| | Damage multiplier ×2 / ×3 / ×4 / ×5 / ×10 (enemies only) | F4 cycles |
| | Kill everything around — every enemy and animal nearby dies at once | Ctrl+F2 |
| Movement | No collision — walk through objects | F6 |
| | Infinite double jump | F7 |
| | Infinite air dash | F8 |
| | No pod cooldown | F9 |
| Teleports | Live coordinates, two save/teleport points (the game's own warp call) | F10 / F11, Shift+F10 / Shift+F11 |
| | 16 locations (the game's own fast-travel arrival points: Resistance Camp, City Ruins, Desert, Forest Castle, Amusement Park and more) | — |
| | 46 speedrun points with descriptions (20 RedDots, 26 A ending) | — |
| Items | Infinite consumables, endless buffs | — |
| World | Save anywhere, system menu anywhere, fast drown recovery, no Pascal AI, keep slow walk after NPC dialogue | Ctrl+F9 / F10 / F11 |
| Trials | Kill the wave (every enemy in the arena trial dies at once) or auto-skip every wave; teleports to the DLC arenas (Trials of Sand, the Forest Zone boss arena). Godmode also keeps the no-hit trial from failing | F2 / — |
| Upgrades | Level +1 or straight to 99 (EXP and HP set the way the game does it), money +10 000 / +100 000 / max, and a live inventory editor: every item and its count, add any item, all materials / recovery ×99, the level 1–4 of every weapon, Pod programs (give any / all), plug-in chips (+8, any type or all of them), outfits and accessories (outfits, hair colours, masks, Pod skins); story / key items and a second OS chip can be given too, after a full-window warning that they may break quests, scripts and the save — written into the running game at once; the same editor works on save files | — |
| Window | Remembers its position and monitor; if that monitor is gone it opens centred | Insert shows / hides |
| Saves | Saves tab: back up, restore (the current saves are backed up first), delete; an automatic backup on start when the saves changed (last 20 kept). Backups live in %APPDATA%\NierTrainer\save_backups | — |
| Save editor | Saves → Edit: name, money, level, every item and its count (add any item, all materials / recovery ×99), weapon levels. Writes the slot file after a backup; load the slot in the game afterwards | — |

One-hit kill and the damage multiplier are exclusive: turning one on switches the other off.

Every key can be rebound on the **Settings** tab (click a key, press the new one; Esc cancels, Backspace
clears). Hotkeys work while the game has focus and the trainer is minimized or hidden.
**Insert** shows the trainer on top of the game (borderless window mode) and hides it again.

| | |
|---|---|
| ![Teleports](docs/screenshots/en-teleports.png) | ![World](docs/screenshots/en-world.png) |

## Usage

1. Download `NierTrainer.exe` from [Releases](../../releases/latest).
2. Run it. It asks for administrator rights (needed to write into the game's code).
3. Start the game, or start it first — the order doesn't matter. Load a save.
4. Toggle what you need with the hotkeys or in the window.
5. **Unload and exit** (or the window's ✕) restores the game's original code. **Turn everything off** does the
   same and keeps the trainer open.

Everything the trainer writes — `trainer.ini` (settings, keys, window position), logs, crash dumps, save backups — lives in `%APPDATA%\NierTrainer`; files an older version left next to the exe are moved there on start. The interface language follows Windows and
can be switched on the Settings tab.

### Updates

On start the trainer compares the SHA-256 of its own exe with the hash GitHub lists for `NierTrainer.exe` in the
latest release (can be turned off on the Settings tab; **Check** there checks right away). If they differ, a banner appears; **Update** downloads
the exe, checks that it matches that hash, swaps it in place, restores the game and restarts. Only
`github.com` / `githubusercontent.com` are contacted.

## Game versions

Patch locations come from community tables made for the 2021 build. The Steam update of November 2026
(new Chinese and Korean languages) recompiled the game and moved code and data, so the trainer never relies
on a fixed address:

1. Each location is found by a signature (unique byte pattern, call targets wildcarded).
2. Locations found this way are anchors: old offset → new offset. Other patches are looked up at their old
   offset shifted by the nearest anchors and accepted **only if the original bytes match exactly**.
3. The player is found the way the game finds it: the controlled-player handle (from the game's own getter)
   resolved through its entity table. Money, inventory and EXP are found through the game's own code that uses
   them. Teleports set the game's own warp grace timer, so the level does not push you back.

If a patch can't be matched it shows *Not found in this game version* and is never written.

| Build | Status |
|---|---|
| Steam, November 2026 (`NieRAutomata.exe`, `NieRAutomataCompat.exe`) | all features, every patch site verified against the executables |
| Steam, 2021 – October 2026 | should work with the original table offsets; not re-tested |

If something doesn't work: **Settings → Copy report** and attach the text to an issue — it lists what was
found where.

If the game crashes: turn on **Settings → Crash dumps** and reproduce it. A `NierTrainer-crash-*.dmp` file and
`NierTrainer.log` (every action, what was found, crash address and stack) appear in `%APPDATA%\NierTrainer`. Attach both.

## Building

Visual Studio 2022 (or Build Tools) with the C++ workload, CMake and Ninja.

```bat
build.bat
```

Output: `build\NierTrainer.exe` — a single static exe (Win32 + Direct3D 11 + Dear ImGui).
Pushing a `v*` tag builds the exe on GitHub Actions and attaches it to a release; the tag must match
`NIER_TRAINER_VERSION` in `src/version.h`.

## Credits

- [NAPT — NieR:Automata Practice Table](https://github.com/aloyark/NieR-Automata-Practice-Table) by aloyark and Jasper
- [NieRHook](https://github.com/Asiern/NieRHook) by Asiern (MIT)
- NieR_Automata.CT by pooperShooter ([FearLess](https://fearlessrevolution.com/viewtopic.php?t=35172))
- [Dear ImGui](https://github.com/ocornut/imgui) by Omar Cornut (MIT)

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Disclaimer

For single-player use. Not affiliated with Square Enix or PlatinumGames. Memory patching can crash the game —
keep backups of your saves. MIT license, see [LICENSE](LICENSE).
