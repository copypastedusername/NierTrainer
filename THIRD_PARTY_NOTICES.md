# Third-party notices

## Dear ImGui

`vendor/imgui` — Copyright (c) 2014-2025 Omar Cornut. MIT License, full text in `vendor/imgui/LICENSE.txt`.

## NieRHook

Several patch locations and byte values (player entity layout, save anywhere, infinite consumables,
endless buffs) come from
[NieRHook](https://github.com/Asiern/NieRHook) by Asier Nuñez.

```
MIT License

Copyright (c) 2021 Asier Nuñez

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Cheat Engine tables (credits)

No code is copied from these tables; the injection points they document were re-implemented here.

- **NAPT — NieR:Automata Practice Table** by aloyark (with scripts by Jasper):
  double jump, air dash, pod cooldown, system menu anywhere, fast drown recovery, Pascal AI,
  no collision, keep slow walk, position pointers and the 46 built-in speedrun warps. <https://github.com/aloyark/NieR-Automata-Practice-Table>
- **NieR_Automata.CT** by pooperShooter (FearLess Cheat Engine): godmode, damage multiplier, insta kill,
  money code. <https://fearlessrevolution.com/viewtopic.php?t=35172>

## NieR-Save-Editor (item, weapon, plug-in chip and Pod program data)

`src/items.h` and `src/chips.h` list item, weapon, plug-in chip and Pod program ids with their English names (and the chip codes / weights), taken from
[QCNX/NieR-Save-Editor](https://github.com/QCNX/NieR-Save-Editor) (`src/data/items.json`, `weapons.json`, `chips.json`, `pods.json`, `src/save/pluginChips.ts`, `podPrograms.ts`),
MIT License, Copyright (c) QCNX. The save slot layout matches the one documented by
[F-SERVO](https://github.com/ArthurHeitmann/F-SERVO) (offsets only; no code or data copied).

## Russian item names

`src/names_ru.h` holds the Russian names of items, weapons, plug-in chips and Pod programs, taken from the
fan translation *NieR:Automata — Russian translation* 1.3 (`NierAutomata_RR_1.3`) by **The Miracle** and **Rindera**.
All credit for the translation goes to them. If they ask, these names will be removed.
