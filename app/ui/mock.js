/* Dev-only fake backend. Active ONLY when window.__TAURI__ is absent, so the UI
 * can be opened in a plain browser for layout work and screenshots.
 * The real app never uses this: all data comes from n7_core::api. */
(function () {
  'use strict';
  if (window.__TAURI__) return;

  const pop = (percent, caveat) => ({
    percent, source_name: 'Example community poll', source_tier: 'community', source_date: '2021-06', caveat: caveat || 'Mock data for UI testing.',
  });
  const ach = (percent) => ({ percent, source_name: 'Example achievement stats', source_tier: 'achievement', source_date: '2024-01', caveat: 'Achievement unlock rate, not a choice share.' });
  const N = 'Recorded in the save and read on import.';

  const model = {
    app_version: '0.1.0-mock',
    sections: [
      { id: 'commander', label: 'Commander' },
      { id: 'relationships', label: 'Relationships' },
      { id: 'missions', label: 'Missions' },
      { id: 'politics', label: 'Galactic politics' },
      { id: 'advanced', label: 'Advanced' },
    ],
    entries: [
      { key: 'gender', kind: 'choice', section: 'commander', title: 'Gender', path: 'gender', ripples: ['ME2', 'ME3'],
        why: [N, 'Carries forward and decides which romances are open.', 'Gender carries into ME2 and ME3 and sets which love interests are available.'],
        options: [{ value: 'female', label: 'Female', note: 'Default female look', popularity: pop(18) }, { value: 'male', label: 'Male', note: 'Default male look', popularity: pop(82) }] },
      { key: 'class', kind: 'choice', section: 'commander', title: 'Class', path: 'class', ripples: ['ME2'],
        why: [N, 'Sets your starting class next time, with a veteran bonus.', 'ME2 lets you keep or change class; a level 60 import adds bonus levels and resources.'],
        options: [['soldier', 'Soldier', 'Weapons'], ['engineer', 'Engineer', 'Tech'], ['adept', 'Adept', 'Biotics'], ['infiltrator', 'Infiltrator', 'Tech + weapons'], ['sentinel', 'Sentinel', 'Tech + biotics'], ['vanguard', 'Vanguard', 'Biotics + weapons']].map(([value, label, note]) => ({ value, label, note })) },
      { key: 'level', kind: 'number', section: 'commander', title: 'Level', path: 'level', ripples: ['ME2'], min: 1, max: 60, step: 1,
        why: [N, 'A high level gives you a head start next time.', 'Level 50+ imports start ME2 at level 2+, level 60 at level 5, plus bonus resources.'] },
      { key: 'origin', kind: 'choice', section: 'commander', title: 'Pre-service history', path: 'origin', ripples: ['ME2', 'ME3'],
        why: [N, 'Echoes in a few personal conversations.', 'Unlocks a background-specific contact or message in ME2 and ME3.'],
        options: [{ value: 'spacer', label: 'Spacer', note: 'Raised on ships' }, { value: 'colonist', label: 'Colonist', note: 'Frontier world' }, { value: 'earthborn', label: 'Earthborn', note: 'City streets' }] },
      { key: 'notoriety', kind: 'choice', section: 'commander', title: 'Psychological profile', path: 'notoriety', ripples: ['ME2', 'ME3'],
        why: [N, 'Your reputation precedes you in a few scenes.', 'Sole Survivor, War Hero and Ruthless each trigger their own side content in ME2 and ME3.'],
        options: [{ value: 'survivor', label: 'Sole Survivor', note: 'Lived through it' }, { value: 'war_hero', label: 'War Hero', note: 'Held the line' }, { value: 'ruthless', label: 'Ruthless', note: 'Got it done' }] },
      { key: 'credits', kind: 'number', section: 'commander', title: 'Credits', path: 'credits', ripples: ['ME2'], min: 0, max: 9999999, step: 1,
        why: [N, 'A fat bank account pays off later.', 'One million credits or more grants a credit and resource bonus on ME2 import.'] },
      { key: 'paragon', kind: 'pr', section: 'commander', title: 'Paragon / Renegade', path: 'paragon', ripples: ['ME2'], min: 0, max: 340,
        why: [N, 'Your moral standing gives you a head start on persuasion.', 'High Paragon or Renegade in ME1 grants starting points in ME2 and unlocks charm/intimidate earlier.'] },
      { key: 'romance', kind: 'choice', section: 'relationships', title: 'Romance', path: 'choices.romance', ripples: ['ME2', 'ME3'],
        why: [N, 'An earlier relationship is remembered, and loyalty gets noticed.', 'Your ME1 partner reacts if you start something new in ME2, and the bond can resume in ME3.'],
        options: [{ value: 'liara', label: 'Liara', note: 'Any Shepard', popularity: pop(37) }, { value: 'ashley', label: 'Ashley', note: 'Male Shepard', popularity: pop(28) }, { value: 'kaidan', label: 'Kaidan', note: 'Female Shepard', popularity: pop(9) }, { value: 'none', label: 'None', note: 'Unattached', popularity: pop(26) }] },
      { key: 'virmire', kind: 'choice', section: 'missions', title: 'Virmire survivor', path: 'choices.virmire', ripples: ['ME2', 'ME3'],
        why: [N, 'Only one of them walks away. The survivor returns down the line.', 'The survivor shows up on Horizon in ME2 and can rejoin your squad in ME3.'],
        options: [{ value: 'ashley', label: 'Ashley', note: 'Kaidan is lost', popularity: pop(65) }, { value: 'kaidan', label: 'Kaidan', note: 'Ashley is lost', popularity: pop(35) }] },
      { key: 'wrex', kind: 'bool', section: 'missions', title: 'Wrex survived', path: 'choices.wrex_alive', ripples: ['ME2', 'ME3'],
        why: [N, 'His fate shapes who speaks for his people.', 'Alive, Wrex leads the krogan; if not, his brother does, which changes a major ME3 arc.'] },
      { key: 'rachni', kind: 'choice', section: 'missions', title: 'Rachni Queen', path: 'choices.rachni', ripples: ['ME2', 'ME3'],
        why: [N, 'A choice that comes back to ask for something.', 'A spared queen resurfaces in ME3 and can join the war effort, or not.'],
        options: [{ value: 'spared', label: 'Spared', note: 'Set free', popularity: ach(59) }, { value: 'killed', label: 'Destroyed', note: 'Ended the line', popularity: ach(41) }] },
      { key: 'council', kind: 'choice', section: 'politics', title: 'The Council', path: 'choices.council', ripples: ['ME2', 'ME3'],
        why: [N, 'Decides the shape of galactic leadership.', 'Saved, the Council stays in power and is warier of you in ME2; abandoned, a human-led council takes over.'],
        options: [{ value: 'saved', label: 'Saved', note: 'Fleet sent in', popularity: { percent: 67, source_name: 'Example official telemetry', source_tier: 'official', source_date: '2012-03', caveat: '' } }, { value: 'abandoned', label: 'Abandoned', note: 'Fleet held back', popularity: { percent: 33, source_name: 'Example official telemetry', source_tier: 'official', source_date: '2012-03', caveat: '' } }] },
      { key: 'councilor', kind: 'choice', section: 'politics', title: 'Human Councilor', path: 'choices.councilor', ripples: ['ME2', 'ME3'],
        why: [N, 'Changes who holds humanity’s seat.', 'Anderson or Udina sits on the Council in ME2, changing Citadel meetings and ME3 politics.'],
        options: [{ value: 'anderson', label: 'Anderson', note: 'The soldier' }, { value: 'udina', label: 'Udina', note: 'The diplomat' }] },
      { key: 'minor', kind: 'minor', section: 'advanced', title: 'Minor flags', path: 'minor', ripples: ['ME2', 'ME3'],
        why: ['Small side-quest outcomes. Defaults are fine for most players.', 'Side quests that earn a line of dialogue or an email later.', 'Side quests that earn a line of dialogue, a news report or an email in ME2 and ME3.'] },
    ],
    presets: [
      { id: 'paragon', label: 'Classic Paragon', description: 'Saved everyone, Council rescued, Anderson on the Council.' },
      { id: 'renegade', label: 'Ruthless Renegade', description: 'Hard choices all the way down.' },
    ],
    minor: [
      { key: 'helena_blake', label: 'Let Helena Blake go', group: 'Citadel', kind: 'bool', note: 'She runs a charity in ME2.' },
      { key: 'conrad_verner', label: 'Helped Conrad Verner', group: 'Citadel', kind: 'bool', note: 'He shows up again, enthusiastically.' },
      { key: 'shiala', label: 'Spared Shiala', group: 'Feros', kind: 'bool', note: 'Appears on Illium in ME2.' },
      { key: 'zhu_colonists', label: "Saved Zhu's Hope colonists", group: 'Feros', kind: 'bool', note: '' },
      { key: 'gianna', label: 'Helped Gianna Parasini', group: 'Noveria', kind: 'bool', note: 'Cameo on Illium.' },
      { key: 'codex_entries', label: 'Codex entries found', group: 'Completion', kind: 'int', note: 'Cosmetic; counted on import.' },
    ],
    stats_sources: [
      { name: 'Example community poll', url: 'https://example.com/poll', date: '2021-06', tier: 'community' },
      { name: 'Example official telemetry', url: 'https://example.com/telemetry', date: '2012-03', tier: 'official' },
      { name: 'Example achievement stats', url: 'https://example.com/achievements', date: '2024-01', tier: 'achievement' },
    ],
    stats_disclaimer: 'Player percentages are approximate and come from public sources of varying quality.',
  };

  const defaults = {
    schema: 1, first_name: 'Jane', gender: 'female', class: 'soldier', level: 60, origin: 'spacer', notoriety: 'war_hero',
    credits: 1000000, pr_auto: true, paragon: 0, renegade: 0, pr_adjust: 0, face_code: '', head_morph: null, hours_played: 40,
    choices: { romance: 'liara', virmire: 'kaidan', wrex_alive: true, rachni: 'spared', council: 'saved', councilor: 'anderson' },
    minor: { helena_blake: true, conrad_verner: true, shiala: true, zhu_colonists: true, gianna: false, codex_entries: 120 },
    spoiler: 'light',
  };

  const clone = (o) => JSON.parse(JSON.stringify(o));
  const label = (path, v) => {
    const e = model.entries.find((x) => x.path === path);
    const o = e && (e.options || []).find((x) => x.value === v);
    return o ? o.label : String(v);
  };

  function rules(p) {
    const c = p.choices;
    const out = [];
    if (c.romance === 'ashley' && p.gender === 'female') {
      out.push({ id: 'romance_ashley_male', severity: 'block', entries: ['romance', 'gender'],
        message: 'Ashley only romances a male Shepard. Switch gender or pick another romance.',
        fixes: [{ label: 'Switch to male Shepard' }, { label: 'Romance Liara instead' }] });
    }
    if (c.romance === 'kaidan' && p.gender === 'male') {
      out.push({ id: 'romance_kaidan_female', severity: 'block', entries: ['romance', 'gender'],
        message: 'Kaidan only romances a female Shepard. Switch gender or pick another romance.',
        fixes: [{ label: 'Switch to female Shepard' }, { label: 'Romance Liara instead' }] });
    }
    if ((c.romance === 'ashley' || c.romance === 'kaidan') && c.romance !== c.virmire) {
      out.push({ id: 'romance_lost_virmire', severity: 'warn', entries: ['virmire', 'romance'],
        message: 'Your romance partner is the one lost on Virmire, so the romance ends there and will not carry over.',
        fixes: [{ label: `Make ${label('choices.romance', c.romance)} the survivor` }] });
    }
    return out;
  }

  const FIXES = {
    romance_ashley_male: [(p) => { p.gender = 'male'; }, (p) => { p.choices.romance = 'liara'; }],
    romance_kaidan_female: [(p) => { p.gender = 'female'; }, (p) => { p.choices.romance = 'liara'; }],
    romance_lost_virmire: [(p) => { p.choices.virmire = p.choices.romance; }],
  };

  function prOf(p) {
    if (!p.pr_auto) {
      const t = Math.max(1, p.paragon + p.renegade);
      return { paragon: p.paragon, renegade: p.renegade, paragon_pct: (100 * p.paragon) / t, renegade_pct: (100 * p.renegade) / t, auto: false };
    }
    const c = p.choices;
    let par = 60, ren = 20;
    if (c.wrex_alive) par += 30; else ren += 30;
    if (c.rachni === 'spared') par += 25; else ren += 25;
    if (c.council === 'saved') par += 45; else ren += 45;
    if (c.councilor === 'anderson') par += 20; else ren += 20;
    if (p.notoriety === 'ruthless') ren += 30; else if (p.notoriety === 'war_hero') par += 20;
    let pct = (100 * par) / (par + ren) + (p.pr_adjust || 0);
    pct = Math.max(0, Math.min(100, pct));
    const total = 280;
    return { paragon: Math.round((total * pct) / 100), renegade: Math.round((total * (100 - pct)) / 100), paragon_pct: pct, renegade_pct: 100 - pct, auto: true };
  }

  function evaluate(p) {
    const conflicts = rules(p);
    const pr = prOf(p);
    const c = p.choices;
    const autofixes = [];
    if (c.rachni === 'killed') autofixes.push({ id: 'rachni_quest', message: 'Noveria quest marked complete (Rachni Queen destroyed).' });
    if (c.council === 'abandoned') autofixes.push({ id: 'council_dead', message: 'Council members set to deceased.' });
    const romance = c.romance === 'none' ? 'Stayed unattached' : `Romanced ${label('choices.romance', c.romance)}`;
    const dossier = `Commander ${p.first_name || ''} Shepard. ${label('gender', p.gender)} ${label('class', p.class)}, level ${p.level}, ` +
      `${label('origin', p.origin).toLowerCase()} upbringing, known as a ${label('notoriety', p.notoriety)}. ${romance}. ` +
      `${label('choices.virmire', c.virmire)} survived Virmire; Wrex ${c.wrex_alive ? 'lived' : 'did not'}. Rachni Queen ${label('choices.rachni', c.rachni).toLowerCase()}. ` +
      `The Council was ${label('choices.council', c.council).toLowerCase()} and ${label('choices.councilor', c.councilor)} took humanity’s seat.`;
    const bonus = [];
    if (p.level >= 60) bonus.push('Starts ME2 at level 5 (level 60 import)');
    else if (p.level >= 50) bonus.push('Starts ME2 at level 2+ (level 50+ import)');
    if (pr.paragon >= 190) bonus.push('+190 Paragon starting bonus');
    if (pr.renegade >= 190) bonus.push('+190 Renegade starting bonus');
    if (p.credits >= 1000000) bonus.push('+100,000 credits and bonus resources');
    return { conflicts, autofixes, pr, dossier, can_export: !conflicts.some((x) => x.severity === 'block'), import_bonuses: bonus };
  }

  const PRESETS = {
    paragon: (p) => Object.assign(p.choices, { wrex_alive: true, rachni: 'spared', council: 'saved', councilor: 'anderson' }) && Object.assign(p, { notoriety: 'war_hero', pr_auto: true, pr_adjust: 15 }),
    renegade: (p) => Object.assign(p.choices, { wrex_alive: false, rachni: 'killed', council: 'abandoned', councilor: 'udina', virmire: 'ashley' }) && Object.assign(p, { notoriety: 'ruthless', pr_auto: true, pr_adjust: -15 }),
  };

  const delay = (v) => new Promise((r) => setTimeout(() => r(v), 15));
  const fail = (m) => Promise.reject(new Error(m));

  const commands = {
    get_model: () => clone(model),
    default_profile: () => clone(defaults),
    evaluate: ({ profile }) => evaluate(profile),
    apply_fix: ({ profile, ruleId, fixIndex }) => {
      const f = (FIXES[ruleId] || [])[fixIndex];
      if (!f) throw new Error(`unknown fix ${ruleId}#${fixIndex}`);
      const p = clone(profile); f(p); return p;
    },
    apply_preset: ({ profile, presetId }) => {
      const f = PRESETS[presetId];
      if (!f) throw new Error(`unknown preset ${presetId}`);
      const p = clone(profile); f(p); return p;
    },
    validate: ({ profile }) => {
      const ok = !!profile.first_name;
      return {
        ok,
        checks: [
          { label: 'Template parsed', ok: true, detail: 'ME1 LE end-game template v1' },
          { label: 'Plot flags written', ok: true, detail: '214 flags, 38 integers' },
          { label: 'Checksum', ok: true, detail: 'CRC32 0x1a2b3c4d' },
          { label: 'Character name', ok, detail: ok ? `"${profile.first_name}"` : 'First name is empty' },
          { label: 'ME2 import dry-run', ok: true, detail: 'Accepted' },
        ],
        file_name: 'Char_02.pcsav', bytes: 482113,
      };
    },
    detect_save_folder: () => ({
      found: true,
      path: 'C:\\Users\\Jane\\Documents\\BioWare\\Mass Effect Legendary Edition\\Save\\ME1',
      char_dir: 'Jane_00_Soldier_123456',
      existing: ['Char_01.pcsav'],
      next_slot: 2,
    }),
    export_save: ({ opts }) => ({
      path: `${opts.folder}\\Jane_00_Soldier_123456\\Char_02.pcsav`,
      backup_path: opts.backup ? `${opts.folder}\\N7Backups\\2026-12-05_1200` : null,
    }),
    load_profile: () => clone(defaults),
    save_profile: () => null,
    import_face: ({ profile }) => Object.assign(clone(profile), { head_morph: { mock: true } }),
  };

  window.N7Mock = {
    invoke(cmd, args) {
      const f = commands[cmd];
      if (!f) return fail(`mock: no command ${cmd}`);
      try { return delay(f(args || {})); } catch (e) { return fail(e.message); }
    },
    openDialog: (o) => delay(o && o.directory ? 'C:\\Users\\Jane\\Desktop\\ME1 Saves' : 'C:\\Users\\Jane\\Desktop\\jane.n7profile.json'),
    saveDialog: (o) => delay(`C:\\Users\\Jane\\Desktop\\${(o && o.defaultPath) || 'profile.n7profile.json'}`),
    openUrl: (url) => { window.open(url, '_blank', 'noopener'); return delay(); },
  };
})();
