# How the synthetic template works

N7 Training Program never ships, embeds or patches anyone else's save. Each export is
generated from scratch out of four bundled sources:

1. **Your profile** (`.n7profile.json`): name, gender, class, level, origin, service
   history, credits, Paragon/Renegade, face, and every choice.
2. **The flag catalog** (`data/me1_import_flags.json`): the plot IDs that each choice sets
   or clears, the end-game state block, and parent flags.
3. **The end-game baseline** (`data/end_game_baseline.json`): 685 story-progress bool IDs
   and a few ints that were set in every one of ten independent end-game saves (male and
   female, Paragon and Renegade, LE and OT). It holds plot IDs only. IDs the catalog controls
   are excluded, so the baseline can never contradict a choice. Bring Down the Sky's group
   (`DLC_UNC`) is left out when you say you never played it.
4. **Class data** (`data/me1_le_classes.json`, from Trilogy Save Editor): class name string,
   talents and starting gear per class.

## Order of writes (`crates/n7-core/src/template.rs`)

1. Baseline bools, ints and floats.
2. Catalog `end_state` (world progress, huddles, `Game_Complete` 6530 and `ME_Complete` 6795,
   squad in-party flags cleared).
3. Identity: 4639 is-female plus the gender side effects, origin (int 1), service history
   (int 2), Paragon (int 47) and Renegade (int 46).
4. Each decision's chosen option: its set bools, clear bools and ints.
5. Minor carry-overs from the Advanced tab.
6. Parents: any child flag that is set also sets its parent.
7. 6894 `PlaythroughComplete` cleared, so it is never a New Game+ export.

Before any of this, the rules engine normalizes the profile (auto-fixes) and the build
refuses to run while a blocking conflict remains.

## Player record

| Field | Value |
|---|---|
| Name, gender, class, level, origin, service history, credits, face | from the profile |
| Last name | string ref 125303 ("Shepard") |
| Talents | the class's talent list with every rank at 0, plus `(level - 1) * 2` unspent points (approximate) |
| Gear | class armor, grenade, omni-tool and biotic amp, plus an Elkoss Combine pistol, shotgun, assault rifle and sniper rifle, item level `min(10, 1 + level / 6)` |
| XP | approximate, interpolated from real end-game saves; the level field is what imports read |
| Spectre rank | 5 (end-game) |
| Journal, codex, squad | empty (ME2 does not import them) |

## Validation

`crates/n7-core/src/validate.rs` builds the file in memory, then checks the CRC, decompresses,
re-parses, re-serializes byte for byte, checks the export structure and identity, confirms
every chosen option's flags are present, and checks Paragon/Renegade and the end-game flags.
Export is refused unless every check passes.

## Not verified yet

These need an in-game test (generate an export, import it into ME2 LE, and check):

- The game accepts a character export whose journal and codex are empty.
- Approximate XP and unspent talent points cause no problem when the export is loaded.
- Human councilor flags 5434/5435 (no real save has confirmed them yet).
- Garrus's outlook threshold, and how ME2 derives Khalisah's "looked good/bad".
