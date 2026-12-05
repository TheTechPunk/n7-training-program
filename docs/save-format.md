# ME1 Legendary Edition save format (as N7 Training Program reads and writes it)

Reference: Trilogy Save Editor's `mass_effect_1_le` module (CeCILL 2.1). Our code is in
`crates/n7-core/src/format/`.

## Container (`.pcsav`)

| Offset | Field |
|---|---|
| 0 | magic `C1 83 2A 9E` |
| 4 | block size, `0x40000` |
| 8 | total compressed size |
| 12 | total uncompressed size |
| 16 | per chunk: compressed size, uncompressed size (the last chunk is shorter than a block) |
| … | zlib streams, one per chunk |
| end-12 | CRC-32/BZIP2 of every byte before it |
| end-8 | compression flag, `1` = zlib |
| end-4 | uncompressed size |

## Body (save version 50)

`version`, `character_id`, `created_date`, **plot table**, journal, codex, `timestamp`,
`seconds_played`, **player record**, `base_level_name`, `map_name`, `parent_map_name`,
location, rotation, squad, `display_name`, `file_name`, then (career saves only) the world
state that a character export omits.

Primitives: `bool` is a u32, arrays and maps carry a u32 count, `Option` is a bool flag plus
the value, strings are an i32 length that counts the NUL (positive = 8-bit, negative =
UTF-16LE), small enums are one byte.

### Plot table

Bools are a u32 bitfield, least significant bit first, so plot bool `n` is bit `n % 32` of
word `n / 32`. Then ints, then floats, each indexed by plot ID. LE1 tables are 244 words,
150 ints and 46 floats.

### Character export vs career save

A character export (`Save\ME1\Char\Char_NN.pcsav`) is written when `Game_Complete` (6530)
fires after Sovereign dies. ME2 LE imports from this file. It has base level `BIOA_CRD00`,
an empty squad and no world section. Its `file_name` follows
`Char_NN-level-notoriety-origin-class-day-month-year-hours-minutes`.

### Verification

`cargo test -p n7-core` round-trips synthetic exports. With `N7_SAMPLE_DIR` pointing at real
saves, `tests/samples.rs` checks that every body re-serializes byte for byte. All 16 LE
sample saves used during development pass (the recompressed file differs only in zlib
encoder output, which the game does not care about).
