"""Converts Trilogy Save Editor's ME1 LE class and item databases (RON) to JSON.

Source: https://github.com/KarlitosVII/trilogy-save-editor/tree/master/databases
License: CeCILL 2.1 (GPL-compatible), (c) Karlitos. See THIRD_PARTY.md.

Usage: python tools/convert_tse_db.py <tse>/databases data/
"""
import json, re, sys, os

src, dst = sys.argv[1], sys.argv[2]

def strip_comments(s):
    return re.sub(r'//[^\n]*', '', s)

# Item DB: ( item_id: N, manufacturer_id: M, ): "Name",
items = []
s = strip_comments(open(os.path.join(src, 'me1_item_db.ron'), encoding='utf-8').read())
for m in re.finditer(r'\(\s*item_id:\s*(-?\d+),\s*manufacturer_id:\s*(-?\d+),?\s*\):\s*"([^"]*)"', s):
    items.append({'item_id': int(m.group(1)), 'manufacturer_id': int(m.group(2)), 'name': m.group(3)})
json.dump({'_source': 'Trilogy Save Editor databases/me1_item_db.ron (CeCILL 2.1, Karlitos)', 'items': items},
          open(os.path.join(dst, 'me1_le_items.json'), 'w'), indent=1)

# Class DB: RON structs -> JSON objects.
s = strip_comments(open(os.path.join(src, 'me1_le_player_class_db.ron'), encoding='utf-8').read())
s = s.strip()
s = s[1:-1] if s.startswith('(') and s.endswith(')') else s  # outer tuple
s = re.sub(r'item_level:\s*([A-Za-z]+)', lambda m: 'item_level: "%s"' % m.group(1), s)
s = re.sub(r'player_class:\s*([A-Za-z]+)', lambda m: 'player_class: "%s"' % m.group(1).lower(), s)
s = re.sub(r'([A-Za-z_]+):', r'"\1":', s)
s = s.replace('(', '{').replace(')', '}')
s = re.sub(r',(\s*[}\]])', r'\1', s)
levels = ["None", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"]
classes = json.loads(s)
for c in classes:
    for k in ('armor', 'omni_tool', 'bio_amp'):
        c[k]['item_level'] = levels.index(c[k]['item_level'])
json.dump({'_source': 'Trilogy Save Editor databases/me1_le_player_class_db.ron (CeCILL 2.1, Karlitos)', 'classes': classes},
          open(os.path.join(dst, 'me1_le_classes.json'), 'w'), indent=1)
print(len(items), 'items,', len(classes), 'classes')
