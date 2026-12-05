# Third-party material

N7 Training Program is licensed under the GNU General Public License v3.0 or later
(see `LICENSE`). It builds on the following work.

## Trilogy Save Editor (CeCILL 2.1)

- Project: https://github.com/KarlitosVII/trilogy-save-editor, (c) Karlitos.
- License: CeCILL 2.1, which is compatible with the GNU GPL (CeCILL 2.1, article 5.3.4).
- What we use:
  - The ME1 Legendary Edition save layout (field order and types), re-implemented in
    `crates/n7-core/src/format/le_data.rs` and `le.rs`.
  - `data/me1_le_classes.json` and `data/me1_le_items.json`, converted from TSE's
    `databases/me1_le_player_class_db.ron` and `databases/me1_item_db.ron` by
    `tools/convert_tse_db.py`.
  - Plot ID references used while building `data/me1_import_flags.json`.

## Choice popularity statistics

`data/me1_choice_stats.json` restates published percentages with attribution. Each entry
names its source (BioWare/EA infographics and posts, Steam global achievement stats, and a
fan survey). No images or artwork from those sources are included.

## Save analysis

The end-game baseline (`data/end_game_baseline.json`) lists plot **IDs only**. They were
derived by intersecting the flags set in ten independent end-game saves. Those saves belong
to other players, were used for analysis only, and are not part of this repository; no
bytes from them are copied into generated saves.

## Fonts and icons

See `app/` for the bundled IBM Plex fonts (SIL Open Font License 1.1) and the app icon.

## Trademarks

Mass Effect is a trademark of Electronic Arts Inc. This is an unofficial fan tool, not
affiliated with or endorsed by Electronic Arts or BioWare.
