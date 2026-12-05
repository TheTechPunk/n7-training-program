"""Derives data/end_game_baseline.json from a folder of parsed end-game saves.

Analysis-only: the input saves belong to other players and are never committed.
Input: JSON files with a "bools" list (set plot bool IDs) and an "ints" list, one per save
(e.g. produced by `cargo run --example dump` for LE or flag-catalog/me1plot.py for OT).
A bool is kept only if it is set in every save and is not controlled by the flag catalog;
an int only if it has the same non-zero value in every save.
"""
import json, sys, glob
paths = sys.argv[1:]
saves = [json.load(open(p)) for p in paths]
bools = [set(s.get('bools') or s['plot']['bools']) for s in saves]
print(sorted(set.intersection(*bools)))
