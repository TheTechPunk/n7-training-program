/* N7 Training Program UI. Plain JS, no framework.
 * Talks to the Rust backend through Tauri IPC (window.__TAURI__), or to
 * mock.js (window.N7Mock) when opened in an ordinary browser. */
(function () {
  'use strict';

  // ---------- backend bridge ----------
  const T = window.__TAURI__;
  const backend = T ? {
    invoke: (cmd, args) => T.core.invoke(cmd, args || {}),
    openDialog: (options) => (T.dialog && T.dialog.open) ? T.dialog.open(options) : T.core.invoke('plugin:dialog|open', { options }),
    saveDialog: (options) => (T.dialog && T.dialog.save) ? T.dialog.save(options) : T.core.invoke('plugin:dialog|save', { options }),
    openUrl: (url) => (T.opener && T.opener.openUrl) ? T.opener.openUrl(url) : T.core.invoke('plugin:opener|open_url', { url }),
  } : window.N7Mock;

  if (!backend) {
    document.body.textContent = 'Backend unavailable.';
    return;
  }

  const PROFILE_FILTERS = [{ name: 'N7 profile', extensions: ['n7profile.json', 'json'] }];
  const SAVE_FILTERS = [{ name: 'ME1 LE save', extensions: ['pcsav'] }];
  const SPOILERS = [['none', 'None'], ['light', 'Light'], ['full', 'Full']];
  const SPOILER_IDX = { none: 0, light: 1, full: 2 };

  // ---------- state ----------
  const S = {
    model: null,
    profile: null,
    evaluation: null,
    current: null,           // entry key
    folderInfo: null,
    folder: null,            // user-chosen folder override
    report: null,            // last validation report (for current profile)
    busy: false,
    evalTimer: 0,
    evalSeq: 0,
  };

  const $ = (sel) => document.querySelector(sel);
  const el = (tag, attrs, ...kids) => {
    const n = document.createElement(tag);
    if (attrs) {
      for (const [k, v] of Object.entries(attrs)) {
        if (v === null || v === undefined || v === false) continue;
        if (k === 'class') n.className = v;
        else if (k === 'text') n.textContent = v;
        else if (k.startsWith('on')) n.addEventListener(k.slice(2), v);
        else n.setAttribute(k, v === true ? '' : String(v));
      }
    }
    for (const kid of kids.flat()) {
      if (kid === null || kid === undefined || kid === false) continue;
      n.append(kid instanceof Node ? kid : document.createTextNode(String(kid)));
    }
    return n;
  };

  // ---------- profile path helpers ----------
  function getPath(obj, path) {
    return path.split('.').reduce((o, k) => (o == null ? undefined : o[k]), obj);
  }
  function setPath(obj, path, value) {
    const keys = path.split('.');
    let o = obj;
    for (let i = 0; i < keys.length - 1; i++) {
      if (o[keys[i]] == null || typeof o[keys[i]] !== 'object') o[keys[i]] = {};
      o = o[keys[i]];
    }
    o[keys[keys.length - 1]] = value;
  }

  const entries = () => S.model.entries;
  const entryByKey = (k) => S.model.entries.find((e) => e.key === k);
  const spoilerLevel = () => SPOILER_IDX[S.profile.spoiler] ?? 1;
  const conflicts = () => (S.evaluation && S.evaluation.conflicts) || [];
  const blockers = () => conflicts().filter((c) => c.severity === 'block');
  const conflictsFor = (key) => conflicts().filter((c) => (c.entries || []).includes(key));

  function optionsFor(entry) {
    if (entry.options && entry.options.length) return entry.options;
    if (entry.kind === 'bool') return [{ value: true, label: 'Yes' }, { value: false, label: 'No' }];
    return [];
  }

  /** Current value of a minor flag: profile override, else model default. */
  function minorValue(m) {
    const M = S.profile.minor || {};
    if (Object.prototype.hasOwnProperty.call(M, m.key)) return M[m.key];
    return m.default !== undefined ? m.default : (m.kind === 'int' ? 0 : false);
  }

  const fmtNum = (n) => (typeof n === 'number' ? n.toLocaleString('en-US') : String(n ?? ''));

  function displayValue(entry) {
    const v = getPath(S.profile, entry.path);
    switch (entry.kind) {
      case 'choice':
      case 'bool': {
        const o = optionsFor(entry).find((x) => x.value === v);
        return o ? o.label : (v === undefined || v === null ? 'Not set' : String(v));
      }
      case 'number': return fmtNum(v);
      case 'text': return v ? String(v) : '(blank)';
      case 'pr': {
        const pr = S.evaluation && S.evaluation.pr;
        const tag = S.profile.pr_auto ? 'auto' : 'manual';
        return pr ? `P ${pr.paragon} / R ${pr.renegade} · ${tag}` : tag;
      }
      case 'minor': {
        const items = S.model.minor || [];
        const on = items.filter((m) => { const x = minorValue(m); return x === true || (typeof x === 'number' && x > 0); }).length;
        return `${on} of ${items.length} set`;
      }
      default: return v === undefined ? '' : String(v);
    }
  }

  // ---------- toasts ----------
  function toast(message, kind, detail) {
    const t = el('div', { class: 'toast ' + (kind || ''), role: kind === 'error' ? 'alert' : 'status' }, message,
      detail ? el('span', { class: 'mono', text: detail }) : null);
    $('#toasts').append(t);
    setTimeout(() => t.remove(), kind === 'error' ? 9000 : 6000);
  }
  const errText = (e) => (e && e.message) ? e.message : String(e);

  // ---------- profile changes ----------
  /** Call after mutating S.profile in place (or replacing it). */
  function profileChanged(opts) {
    opts = opts || {};
    S.report = null;
    if (opts.main) renderMain();
    if (opts.header) renderHeader();
    renderNav();
    renderRailInputs();
    renderExport();
    scheduleEvaluate();
  }

  function replaceProfile(p, opts) {
    S.profile = p;
    profileChanged(Object.assign({ main: true, header: true }, opts));
  }

  function scheduleEvaluate() {
    clearTimeout(S.evalTimer);
    S.evalTimer = setTimeout(runEvaluate, 80);
  }

  async function runEvaluate() {
    const seq = ++S.evalSeq;
    try {
      const ev = await backend.invoke('evaluate', { profile: S.profile });
      if (seq !== S.evalSeq) return; // a newer evaluation is in flight
      S.evaluation = ev;
      renderEvaluation();
    } catch (e) {
      toast('Could not evaluate profile', 'error', errText(e));
    }
  }

  function renderEvaluation() {
    renderBanner();
    renderNav();
    renderAlerts();
    renderDossier();
    renderPrFigures();
    renderExport();
  }

  // ---------- header ----------
  function renderHeader() {
    const presets = $('#presets');
    const list = S.model.presets || [];
    if (list.length <= 3) {
      presets.replaceChildren(...list.map((p) =>
        el('button', { type: 'button', class: 'pill', title: p.description || '', onclick: () => applyPreset(p) }, p.label)));
    } else {
      // Many archetypes: a compact picker keeps the header on one line.
      const sel = el('select', {
        class: 'pill pill-select', 'aria-labelledby': 'preset-label',
        onchange: (ev) => {
          const p = list.find((x) => x.id === ev.target.value);
          ev.target.value = '';
          if (p) applyPreset(p);
        },
      },
      el('option', { value: '' }, 'Apply an archetype…'),
      ...list.map((p) => el('option', { value: p.id, title: p.description || '' }, p.description ? `${p.label} · ${p.description}` : p.label)));
      presets.replaceChildren(sel);
    }
    const sp = $('#spoilers');
    sp.replaceChildren(...SPOILERS.map(([v, label]) =>
      el('button', {
        type: 'button', class: 'pill', 'aria-pressed': S.profile.spoiler === v ? 'true' : 'false',
        onclick: () => { S.profile.spoiler = v; profileChanged({ main: true, header: true }); },
      }, label)));
  }

  async function applyPreset(p) {
    try {
      const np = await backend.invoke('apply_preset', { profile: S.profile, presetId: p.id });
      replaceProfile(np);
      toast(`Preset applied: ${p.label}`, 'success');
    } catch (e) { toast('Preset failed', 'error', errText(e)); }
  }

  // ---------- banner ----------
  function renderBanner() {
    const b = $('#banner');
    const bl = blockers();
    if (!bl.length) { b.hidden = true; b.replaceChildren(); return; }
    b.hidden = false;
    const icon = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    icon.setAttribute('width', '18'); icon.setAttribute('height', '18'); icon.setAttribute('viewBox', '0 0 16 16'); icon.setAttribute('aria-hidden', 'true');
    icon.innerHTML = '<path d="M8 1 L15 14 H1 Z" fill="none" stroke="#a50d26" stroke-width="1.6"></path><path d="M8 6 V9.5 M8 11.5 V12" stroke="#a50d26" stroke-width="1.6"></path>';
    const n = bl.length;
    const seen = new Set();
    const gos = [];
    for (const c of bl) {
      const keys = (c.entries || []).filter((k) => entryByKey(k));
      const key = keys.find((k) => !seen.has(k));
      if (!key) continue;
      seen.add(key);
      gos.push(el('button', { type: 'button', class: 'btn-goto', title: c.message, onclick: () => goTo(key, true) }, `Go to ${entryByKey(key).title}`));
    }
    b.replaceChildren(icon, el('strong', null, `${n} entry conflict${n > 1 ? 's' : ''}. Export is blocked until fixed.`), ...gos);
  }

  // ---------- nav ----------
  function renderNav() {
    const nav = $('#nav');
    const kids = [];
    for (const sec of S.model.sections) {
      const list = entries().filter((e) => e.section === sec.id);
      if (!list.length) continue;
      kids.push(el('div', { class: 'nav-section', id: `sec-${sec.id}` }, sec.label));
      for (const e of list) {
        const cs = conflictsFor(e.key);
        const block = cs.some((c) => c.severity === 'block');
        const warn = !block && cs.length > 0;
        const cur = e.key === S.current;
        kids.push(el('button', {
          type: 'button',
          class: 'nav-item' + (block ? ' conflict' : warn ? ' warn' : ''),
          'aria-current': cur ? 'page' : null,
          'data-key': e.key,
          onclick: () => goTo(e.key),
          onkeydown: navKey,
        },
        el('span', { class: 'nav-top' },
          el('span', { class: 'nav-title' }, e.title),
          block ? el('span', { class: 'nav-flag' }, 'CONFLICT') : warn ? el('span', { class: 'nav-flag warn' }, 'CHECK') : null),
        el('span', { class: 'nav-value' }, displayValue(e))));
      }
    }
    const focusedKey = document.activeElement && document.activeElement.closest && document.activeElement.closest('#nav') ? document.activeElement.dataset.key : null;
    nav.replaceChildren(...kids);
    if (focusedKey) { const f = nav.querySelector(`[data-key="${CSS.escape(focusedKey)}"]`); if (f) f.focus(); }
  }

  function navKey(ev) {
    if (ev.key !== 'ArrowDown' && ev.key !== 'ArrowUp' && ev.key !== 'Home' && ev.key !== 'End') return;
    const items = [...document.querySelectorAll('#nav .nav-item')];
    const i = items.indexOf(ev.currentTarget);
    let j = i;
    if (ev.key === 'ArrowDown') j = Math.min(items.length - 1, i + 1);
    if (ev.key === 'ArrowUp') j = Math.max(0, i - 1);
    if (ev.key === 'Home') j = 0;
    if (ev.key === 'End') j = items.length - 1;
    ev.preventDefault();
    items[j].focus();
  }

  function goTo(key, focusMain) {
    if (!entryByKey(key)) return;
    S.current = key;
    renderNav();
    renderMain();
    $('#main').scrollTop = 0;
    if (focusMain) {
      const first = document.querySelector('#entry .opt.selected, #entry input, #entry .opt');
      (first || $('#main')).focus();
    }
  }

  // ---------- main entry pane ----------
  function renderMain() {
    const e = entryByKey(S.current);
    const box = $('#entry');
    if (!e) { box.replaceChildren(); return; }
    const sec = S.model.sections.find((s) => s.id === e.section);
    const why = (e.why || [])[spoilerLevel()] || (e.why || [])[0] || '';
    box.replaceChildren(
      el('div', { class: 'eyebrow' },
        el('span', { class: 'crumb' }, `Codex / ${sec ? sec.label : e.section}`),
        ...(e.ripples || []).map((r) => el('span', { class: 'ripple' }, `affects ${r}`))),
      el('h1', { class: 'entry-title', id: 'entry-title' }, e.title),
      why ? el('p', { class: 'why' }, why) : null,
      renderRecap(e),
      renderControl(e),
    );
    renderAlerts();
    renderPrFigures();
  }

  // Mission recap: setup sentence plus an underlined outcome that follows the current pick.
  // Hidden at spoiler level None, which shows labels only.
  function renderRecap(e) {
    const r = e.recap;
    if (!r || spoilerLevel() < 1) return null;
    const cur = getPath(S.profile, e.path);
    let out = r.outcomes ? r.outcomes[String(cur)] : null;
    if (out && S.profile.gender) {
      out = out.replace(/\bthemself\b/g, S.profile.gender === 'male' ? 'himself' : 'herself');
    }
    return el('div', { class: 'recap' },
      el('span', { class: 'recap-label' }, 'Mission recap'),
      el('p', { class: 'recap-text' },
        r.setup + ' ',
        out ? el('u', { class: 'recap-outcome', 'aria-live': 'polite' }, out) : null));
  }

  function renderControl(e) {
    switch (e.kind) {
      case 'choice':
      case 'bool': return renderOptions(e);
      case 'number': return renderNumber(e);
      case 'text': return renderText(e);
      case 'pr': return renderPr(e);
      case 'minor': return renderMinor(e);
      default: return el('p', { class: 'hint' }, `Unsupported entry kind: ${e.kind}`);
    }
  }

  function popText(p) {
    if (p.no_data) return 'No published data';
    if (p.combined) return `${Math.round(p.percent)}% combined`;
    return `${Math.round(p.percent)}% of ${p.percent_of || 'players'}`;
  }

  function popTitle(p) {
    if (p.no_data) return 'No source publishes a figure for this option.';
    const one = (q) => {
      const who = q.combined ? ` (${q.combined_label}, counted together)` : '';
      return `${popText(q)}${who} · ${q.source_name}${q.source_date ? ', ' + q.source_date : ''}`;
    };
    const rest = (p.all || []).slice(1).map(one);
    return [one(p), ...rest].join('\n') + (p.caveat ? `\n${p.caveat}` : '');
  }

  function renderOptions(e) {
    const cur = getPath(S.profile, e.path);
    const showNotes = spoilerLevel() >= 1;
    const opts = optionsFor(e);
    const grid = el('div', { class: 'options', role: 'group', 'aria-labelledby': 'entry-title' },
      ...opts.map((o) => {
        const sel = o.value === cur;
        const p = o.popularity ? { ...o.popularity, all: o.popularity_all || [] } : null;
        return el('button', {
          type: 'button', class: 'opt' + (sel ? ' selected' : ''), 'aria-pressed': sel ? 'true' : 'false',
          title: p ? popTitle(p) : null,
          onclick: () => {
            if (o.value === getPath(S.profile, e.path)) return;
            setPath(S.profile, e.path, o.value);
            profileChanged({ main: true });
            const again = [...document.querySelectorAll('#entry .opt')][opts.indexOf(o)];
            if (again) again.focus();
          },
        },
        el('span', { class: 'opt-label' }, o.label),
        showNotes && o.note ? el('span', { class: 'opt-note' }, o.note) : null,
        p ? el('span', { class: 'pop-chip' + (p.no_data ? ' pop-none' : '') }, popText(p)) : null);
      }));
    return el('div', { style: 'display:flex;flex-direction:column;gap:12px' }, grid, renderPopDetails(opts));
  }

  function renderPopDetails(opts) {
    const bySource = new Map();
    for (const o of opts) {
      for (const p of (o.popularity_all && o.popularity_all.length ? o.popularity_all : [o.popularity])) {
      if (!p || p.no_data) continue;
      const k = `${p.source_name}|${p.source_date}|${p.source_tier}|${p.base || ''}|${p.caveat || ''}`;
      if (!bySource.has(k)) bySource.set(k, p);
      }
    }
    if (!bySource.size) return null;
    return el('div', { class: 'pop-details' },
      ...[...bySource.values()].map((p) => el('div', { class: 'pop-line' },
        el('span', null,
          el('strong', null, 'Player stats '),
          p.source_tier ? el('span', { class: `tier tier-${p.source_tier}` }, p.source_tier) : null,
          ` ${p.source_name}${p.source_date ? ' · ' + p.source_date : ''}${p.base ? ' · base: ' + p.base : ''}`),
        p.caveat ? el('span', { class: 'caveat' }, p.caveat) : null)));
  }

  function clampNum(e, v) {
    let n = Number(v);
    if (!Number.isFinite(n)) n = e.min ?? 0;
    if (e.step == null || Number.isInteger(e.step)) n = Math.round(n);
    if (e.min != null) n = Math.max(e.min, n);
    if (e.max != null) n = Math.min(e.max, n);
    return n;
  }

  function renderNumber(e) {
    const id = `num-${e.key}`;
    const input = el('input', {
      id, type: 'number', class: 'big', min: e.min, max: e.max, step: e.step ?? 1, inputmode: 'numeric',
      value: getPath(S.profile, e.path) ?? '',
      oninput: (ev) => {
        if (ev.target.value === '') return;
        const n = Number(ev.target.value);
        if (!Number.isFinite(n)) return;
        setPath(S.profile, e.path, clampNum(e, n));
        profileChanged();
      },
      onchange: (ev) => {
        const n = clampNum(e, ev.target.value);
        ev.target.value = n;
        setPath(S.profile, e.path, n);
        profileChanged();
      },
    });
    const range = (e.min != null && e.max != null) ? `${fmtNum(e.min)} to ${fmtNum(e.max)}` : '';
    return el('div', { class: 'control-row' },
      el('div', { class: 'field' },
        el('label', { for: id, class: 'field-label' }, e.title.toUpperCase()),
        input),
      range ? el('span', { class: 'hint', style: 'padding-bottom:12px' }, `Allowed range: ${range}`) : null);
  }

  function renderText(e) {
    const id = `txt-${e.key}`;
    return el('div', { class: 'control-row' },
      el('div', { class: 'field' },
        el('label', { for: id, class: 'field-label' }, e.title.toUpperCase()),
        el('input', {
          id, type: 'text', class: 'big', maxlength: e.maxlen || 40, autocomplete: 'off', spellcheck: 'false',
          value: getPath(S.profile, e.path) ?? '',
          oninput: (ev) => { setPath(S.profile, e.path, ev.target.value); profileChanged(); },
        })));
  }

  function renderPr(e) {
    const P = S.profile;
    const auto = !!P.pr_auto;
    const toggle = el('label', { class: 'check' },
      el('input', {
        type: 'checkbox', id: 'pr-auto', checked: auto,
        onchange: (ev) => {
          P.pr_auto = ev.target.checked;
          if (!P.pr_auto && S.evaluation && S.evaluation.pr) {
            // Seed manual values with the current estimate.
            P.paragon = S.evaluation.pr.paragon;
            P.renegade = S.evaluation.pr.renegade;
          }
          profileChanged({ main: true });
          const t = $('#pr-auto'); if (t) t.focus();
        },
      }),
      'Auto (estimate from choices)');

    let controls;
    if (auto) {
      const valueLabel = el('span', { class: 'slider-value', id: 'pr-adjust-value' }, adjustText(P.pr_adjust || 0));
      controls = el('div', { class: 'field' },
        el('label', { for: 'pr-adjust', class: 'field-label' }, 'FINE-TUNE'),
        el('div', { class: 'slider-row' },
          el('span', null, 'Renegade'),
          el('input', {
            type: 'range', id: 'pr-adjust', min: -50, max: 50, step: 1, value: P.pr_adjust || 0,
            'aria-valuetext': adjustText(P.pr_adjust || 0),
            oninput: (ev) => {
              P.pr_adjust = Number(ev.target.value);
              valueLabel.textContent = adjustText(P.pr_adjust);
              ev.target.setAttribute('aria-valuetext', adjustText(P.pr_adjust));
              profileChanged();
            },
          }),
          el('span', null, 'Paragon')),
        valueLabel);
    } else {
      const mk = (field, label) => el('div', { class: 'field' },
        el('label', { for: `pr-${field}`, class: 'field-label' }, label),
        el('input', {
          type: 'number', id: `pr-${field}`, min: e.min ?? 0, max: e.max ?? 9999, step: 1, value: P[field] ?? 0,
          oninput: (ev) => {
            if (ev.target.value === '') return;
            P[field] = clampNum({ min: e.min ?? 0, max: e.max ?? 9999 }, ev.target.value);
            profileChanged();
          },
          onchange: (ev) => {
            P[field] = clampNum({ min: e.min ?? 0, max: e.max ?? 9999 }, ev.target.value);
            ev.target.value = P[field];
            profileChanged();
          },
        }));
      controls = el('div', { class: 'control-row' }, mk('paragon', 'PARAGON POINTS'), mk('renegade', 'RENEGADE POINTS'));
    }

    return el('div', { class: 'pr-panel' },
      el('div', { class: 'pr-figures', id: 'pr-figures', 'aria-live': 'polite' }),
      toggle,
      controls,
      el('p', { class: 'hint', style: 'margin:0' }, auto
        ? 'Points are estimated from the decisions you picked; the slider shifts the balance by up to 50 percentage points.'
        : 'Manual mode: these exact values are written to the save.'));
  }

  function adjustText(v) {
    if (!v) return 'No adjustment';
    return `${v > 0 ? '+' : ''}${v} pts toward ${v > 0 ? 'Paragon' : 'Renegade'}`.replace('-', '−');
  }

  function renderPrFigures() {
    const box = $('#pr-figures');
    if (!box) return;
    const pr = S.evaluation && S.evaluation.pr;
    if (!pr) { box.replaceChildren(); return; }
    box.replaceChildren(
      el('div', { class: 'pr-figure paragon' }, el('span', { class: 'num' }, fmtNum(pr.paragon)), el('span', { class: 'lbl' }, `Paragon · ${Math.round(pr.paragon_pct)}%`)),
      el('div', { class: 'pr-figure renegade' }, el('span', { class: 'num' }, fmtNum(pr.renegade)), el('span', { class: 'lbl' }, `Renegade · ${Math.round(pr.renegade_pct)}%`)),
      el('div', { class: 'pr-figure' }, el('span', { class: 'num', style: 'font-size:16px;padding-top:12px' }, pr.auto ? 'Estimated' : 'Manual'), el('span', { class: 'lbl' }, 'Source')));
  }

  function renderMinor() {
    const items = S.model.minor || [];
    const groups = new Map();
    for (const m of items) {
      if (!groups.has(m.group)) groups.set(m.group, []);
      groups.get(m.group).push(m);
    }
    if (!S.profile.minor) S.profile.minor = {};
    const M = S.profile.minor;
    const showNotes = spoilerLevel() >= 1;
    return el('div', { class: 'minor-groups' },
      ...[...groups.entries()].map(([g, list]) => el('fieldset', { class: 'minor-group' },
        el('legend', null, g),
        ...list.map((m) => {
          const id = `minor-${m.key}`;
          const note = showNotes && m.note ? el('span', { class: 'minor-note', id: `${id}-note` }, m.note) : null;
          if (m.kind === 'int') {
            return el('div', { class: 'minor-item' },
              el('div', { class: 'minor-row' },
                el('label', { for: id, class: 'num-label' }, m.label),
                el('input', {
                  id, type: 'number', min: m.min ?? 0, max: m.max ?? null, step: 1, value: Number(minorValue(m)) || 0,
                  'aria-describedby': note ? `${id}-note` : null,
                  oninput: (ev) => { if (ev.target.value === '') return; M[m.key] = clampNum({ min: m.min ?? 0, max: m.max }, ev.target.value); profileChanged(); },
                  onchange: (ev) => { M[m.key] = clampNum({ min: m.min ?? 0, max: m.max }, ev.target.value); ev.target.value = M[m.key]; profileChanged(); },
                })),
              note);
          }
          return el('div', { class: 'minor-item' },
            el('div', { class: 'minor-row' },
              el('label', { class: 'check' },
                el('input', {
                  id, type: 'checkbox', checked: minorValue(m) === true, 'aria-describedby': note ? `${id}-note` : null,
                  onchange: (ev) => {
                    M[m.key] = ev.target.checked;
                    const ex = ev.target.checked ? (m.exclusive_with || []) : [];
                    for (const k of ex) M[k] = false;
                    for (const k of ex) { const other = document.getElementById(`minor-${k}`); if (other) other.checked = false; }
                    profileChanged();
                  },
                }),
                m.label)),
            note);
        }))));
  }

  // ---------- inline alerts ----------
  function renderAlerts() {
    const box = $('#entry-alerts');
    const cs = S.current ? conflictsFor(S.current) : [];
    box.replaceChildren(...cs.map((c) => {
      const block = c.severity === 'block';
      return el('div', { class: 'alert ' + (block ? 'alert-block' : 'alert-warn'), role: block ? 'alert' : 'status' },
        el('p', { style: 'margin:0' }, el('strong', null, block ? 'Conflict. ' : 'Heads up. '), c.message),
        (c.fixes && c.fixes.length) ? el('div', { class: 'alert-fixes' },
          ...c.fixes.map((f, i) => el('button', { type: 'button', class: 'btn-fix', onclick: () => applyFix(c, i) }, f.label))) : null);
    }));
  }

  async function applyFix(c, i) {
    try {
      const np = await backend.invoke('apply_fix', { profile: S.profile, ruleId: c.id, fixIndex: i });
      replaceProfile(np);
      toast(`Fixed: ${c.fixes[i].label}`, 'success');
      const t = document.querySelector('#entry .opt.selected, #entry input');
      if (t) t.focus();
    } catch (e) { toast('Fix failed', 'error', errText(e)); }
  }

  // ---------- dossier ----------
  function renderDossier() {
    const ev = S.evaluation;
    const box = $('#dossier');
    if (!ev) { box.replaceChildren(); return; }
    const pr = ev.pr || { paragon_pct: 0, renegade_pct: 0 };
    const pp = Math.max(0, Math.min(100, Math.round(pr.paragon_pct)));
    const rp = Math.max(0, Math.min(100 - pp, Math.round(pr.renegade_pct)));
    const name = (S.profile.first_name || '').trim();
    const bonuses = ev.import_bonuses || [];
    box.replaceChildren(
      el('div', { class: 'dossier-head' },
        el('h2', null, name ? `Shepard, ${name}` : 'Shepard, Commander'),
        el('span', { class: 'pr-readout' },
          el('span', { class: 'p' }, `Paragon ${pp}%`), ' / ', el('span', { class: 'r' }, `Renegade ${rp}%`))),
      el('div', { class: 'pr-bar', role: 'img', 'aria-label': `Paragon ${pp} percent, Renegade ${rp} percent` },
        el('div', { class: 'p', style: `width:${pp}%` }), el('div', { class: 'r', style: `width:${rp}%` })),
      el('p', { class: 'dossier-text' }, ev.dossier || ''),
      bonuses.length ? el('div', { class: 'import-box' },
        el('h3', null, 'ME2 import'),
        el('ul', null, ...bonuses.map((b) => el('li', null, b)))) : null);
  }

  // ---------- rail: identity + profile files ----------
  function renderRailInputs() {
    const fn = $('#first-name');
    if (document.activeElement !== fn) fn.value = S.profile.first_name || '';
    const fc = $('#face-code');
    if (document.activeElement !== fc) fc.value = S.profile.face_code || '';
    const fs = $('#face-status');
    if (S.profile.head_morph) {
      fs.replaceChildren(el('span', null, '✓ Custom face loaded'),
        el('button', { type: 'button', class: 'btn-link', onclick: () => { S.profile.head_morph = null; profileChanged(); toast('Custom face cleared'); } }, 'Clear'));
    } else fs.replaceChildren();
  }

  function bindRail() {
    $('#first-name').addEventListener('input', (ev) => {
      S.profile.first_name = ev.target.value;
      // keep an in-pane text entry bound to the same path in sync
      const other = document.querySelector('#entry input[type="text"]');
      const ce = entryByKey(S.current);
      if (other && ce && ce.path === 'first_name') other.value = ev.target.value;
      profileChanged();
      renderDossier();
    });
    $('#face-code').addEventListener('input', (ev) => { S.profile.face_code = ev.target.value.trim(); profileChanged(); });
    $('#import-face').addEventListener('click', importFace);
    $('#load-profile').addEventListener('click', loadProfile);
    $('#save-profile').addEventListener('click', saveProfile);
    $('#backup').addEventListener('change', () => { S.report = null; renderExport(); });
    $('#export-btn').addEventListener('click', onExportClick);
  }

  async function importFace() {
    try {
      const path = await backend.openDialog({ title: 'Import face from an ME1 LE save', multiple: false, directory: false, filters: SAVE_FILTERS, defaultPath: currentFolder() || undefined });
      if (!path) return;
      const np = await backend.invoke('import_face', { profile: S.profile, path: String(path) });
      replaceProfile(np);
      toast('Face imported', 'success', String(path));
    } catch (e) { toast('Could not import face', 'error', errText(e)); }
  }

  async function loadProfile() {
    try {
      const path = await backend.openDialog({ title: 'Load N7 profile', multiple: false, directory: false, filters: PROFILE_FILTERS });
      if (!path) return;
      const np = await backend.invoke('load_profile', { path: String(path) });
      replaceProfile(np);
      toast('Profile loaded', 'success', String(path));
    } catch (e) { toast('Could not load profile', 'error', errText(e)); }
  }

  async function saveProfile() {
    try {
      const base = (S.profile.first_name || 'shepard').replace(/[^\w-]+/g, '_') || 'shepard';
      const path = await backend.saveDialog({ title: 'Save N7 profile', defaultPath: `${base}.n7profile.json`, filters: PROFILE_FILTERS });
      if (!path) return;
      await backend.invoke('save_profile', { path: String(path), profile: S.profile });
      toast('Profile saved', 'success', String(path));
    } catch (e) { toast('Could not save profile', 'error', errText(e)); }
  }

  // ---------- export ----------
  const currentFolder = () => S.folder || (S.folderInfo && S.folderInfo.found ? S.folderInfo.path : null);

  async function chooseFolder() {
    try {
      const path = await backend.openDialog({ title: 'Choose your ME1 Legendary Edition save folder', directory: true, multiple: false, defaultPath: currentFolder() || undefined });
      if (!path) return;
      S.folder = String(path);
      S.report = null;
      renderExport();
    } catch (e) { toast('Could not choose folder', 'error', errText(e)); }
  }

  function renderExport() {
    if (!S.profile) return;
    const fi = S.folderInfo;
    const folder = currentFolder();
    const fbox = $('#export-folder');
    const kids = [];
    if (S.folder) {
      kids.push(el('span', { class: 'folder-status ok' }, 'Using chosen folder'));
    } else if (fi && fi.found) {
      kids.push(el('span', { class: 'folder-status ok' }, 'Legendary Edition detected'));
    } else {
      kids.push(el('span', { class: 'folder-status missing' }, fi ? 'Save folder not found' : 'Looking for save folder…'));
    }
    if (folder) kids.push(el('span', { class: 'folder-path', title: folder }, shortPath(folder)));
    else if (fi && fi.path) kids.push(el('span', { class: 'folder-path', title: fi.path }, `Expected: ${shortPath(fi.path)}`));
    if (!S.folder && fi && fi.found && fi.existing) {
      const n = fi.existing.length;
      kids.push(el('span', null, `${n} existing save${n === 1 ? '' : 's'}${fi.next_slot != null ? ` · next slot ${fi.next_slot}` : ''}`));
    }
    kids.push(el('button', { type: 'button', class: 'btn btn-small btn-ghost', style: 'align-self:flex-start;margin-top:4px', onclick: chooseFolder }, folder ? 'Change folder…' : 'Choose folder…'));
    fbox.replaceChildren(...kids);

    const af = (S.evaluation && S.evaluation.autofixes) || [];
    $('#autofixes').replaceChildren(af.length ? el('div', { class: 'autofix-box' },
      el('strong', null, 'Adjusted automatically'),
      el('ul', null, ...af.map((a) => el('li', null, a.message)))) : '');

    const bl = blockers();
    const msg = $('#validate-msg');
    const btn = $('#export-btn');
    const list = $('#checklist');
    btn.className = 'btn-export';
    btn.disabled = S.busy;
    if (bl.length) {
      const n = bl.length;
      msg.className = 'validate-msg blocked';
      msg.textContent = `Blocked: resolve ${n} conflict${n > 1 ? 's' : ''} first.`;
      btn.classList.add('blocked');
      btn.textContent = `RESOLVE ${n} CONFLICT${n > 1 ? 'S' : ''}`;
      list.hidden = true;
      return;
    }
    const r = S.report;
    if (r) {
      list.hidden = false;
      list.replaceChildren(...(r.checks || []).map((c) => el('li', { class: c.ok ? 'pass' : 'fail' },
        el('span', { class: 'mark', 'aria-hidden': 'true' }, c.ok ? '✓' : '✗'),
        el('span', null, el('span', { class: 'sr-only', style: 'position:absolute;left:-9999px' }, c.ok ? 'Passed: ' : 'Failed: '), c.label,
          c.detail ? el('span', { class: 'detail' }, c.detail) : null))));
      for (const w of (r.warnings || [])) {
        list.append(el('li', { class: 'warn' }, el('span', { class: 'mark', 'aria-hidden': 'true' }, '!'),
          el('span', null, el('span', { style: 'position:absolute;left:-9999px' }, 'Warning: '), w)));
      }
    } else {
      list.hidden = true;
      list.replaceChildren();
    }
    if (r && r.ok) {
      if (!folder) {
        msg.className = 'validate-msg blocked';
        msg.textContent = 'Validated. Choose a save folder to export.';
        btn.textContent = 'FORGE SAVE';
        btn.classList.add('forge');
        btn.disabled = true;
      } else {
        msg.className = 'validate-msg ok';
        msg.textContent = `Validated: ${r.file_name || 'save'}${r.bytes ? ` · ${fmtNum(r.bytes)} bytes` : ''}`;
        btn.textContent = 'FORGE SAVE';
        btn.classList.add('forge');
      }
    } else if (r) {
      msg.className = 'validate-msg blocked';
      msg.textContent = 'Validation failed. Fix the items marked ✗ and validate again.';
      btn.textContent = 'VALIDATE';
    } else {
      msg.className = 'validate-msg';
      msg.textContent = 'Not validated yet.';
      btn.textContent = 'VALIDATE';
    }
  }

  function shortPath(p) {
    if (p.length <= 64) return p;
    const parts = p.split(/[\\/]/);
    const sep = p.includes('\\') ? '\\' : '/';
    return '…' + sep + parts.slice(-4).join(sep);
  }

  async function onExportClick() {
    if (S.busy) return;
    const bl = blockers();
    if (bl.length) {
      const key = (bl[0].entries || []).find((k) => entryByKey(k));
      if (key) goTo(key, true);
      return;
    }
    S.busy = true; renderExport();
    try {
      if (!(S.report && S.report.ok)) {
        // Make sure we validate the newest evaluation of the profile.
        S.report = await backend.invoke('validate', { profile: S.profile });
        if (!S.report.ok) toast('Validation found problems', 'error');
      } else {
        const opts = { folder: currentFolder(), slot: null, backup: $('#backup').checked };
        const res = await backend.invoke('export_save', { profile: S.profile, opts });
        toast('Save forged', 'success', res.path + (res.backup_path ? `\nBackup: ${res.backup_path}` : ''));
        S.report = null;
        refreshFolder();
      }
    } catch (e) {
      toast(S.report && S.report.ok ? 'Export failed' : 'Validation failed', 'error', errText(e));
    } finally {
      S.busy = false;
      renderExport();
      $('#export-btn').focus();
    }
  }

  async function refreshFolder() {
    try { S.folderInfo = await backend.invoke('detect_save_folder'); }
    catch (e) { S.folderInfo = { found: false }; }
    renderExport();
  }

  // ---------- updates ----------
  async function checkUpdate(manual) {
    let info;
    try { info = await backend.invoke('check_update'); }
    catch (e) { if (manual) toast('Could not check for updates', 'error', errText(e)); return; }
    const bar = $('#update-bar');
    if (!info.available) {
      bar.hidden = true;
      if (manual) toast(`You're on the latest version (v${info.current}).`, 'ok');
      return;
    }
    const install = el('button', { type: 'button', class: 'update-install', onclick: async () => {
      install.disabled = true;
      install.textContent = 'Downloading and verifying…';
      try { await backend.invoke('install_update'); }
      catch (e) {
        install.disabled = false;
        install.textContent = 'Install and restart';
        toast('Update failed', 'error', errText(e));
      }
    } }, 'Install and restart');
    bar.replaceChildren(
      el('span', null, el('strong', null, `Update available: ${info.latest}`), ` (you have v${info.current}).`),
      install,
      info.page_url ? el('button', { type: 'button', class: 'update-link', onclick: () => backend.openUrl(info.page_url).catch(() => {}) }, "What's new") : null,
      el('button', { type: 'button', class: 'update-link', onclick: () => { bar.hidden = true; } }, 'Later'));
    bar.hidden = false;
  }

  // ---------- footer ----------
  function renderFooter() {
    const m = S.model;
    const srcs = m.stats_sources || [];
    $('#footer').replaceChildren(...[
      m.stats_disclaimer ? el('span', null, m.stats_disclaimer) : null,
      srcs.length ? el('details', { class: 'sources-pop' },
        el('summary', null, `Stats sources (${srcs.length})`),
        el('ul', { class: 'sources' }, ...srcs.map((s) => el('li', null, el('a', {
        href: s.url, target: '_blank', rel: 'noopener noreferrer',
        title: `${s.url}${s.date ? ' (' + s.date + ')' : ''}`,
        onclick: (ev) => { ev.preventDefault(); backend.openUrl(s.url).catch((e) => toast('Could not open link', 'error', errText(e))); },
      }, s.name), s.tier ? el('span', { class: `tier tier-${s.tier}` }, s.tier) : null, s.date ? el('span', { class: 'src-date' }, s.date) : null)))) : null,
      el('button', { type: 'button', class: 'update-check', onclick: () => checkUpdate(true) }, 'Check for updates'),
      /affiliated/i.test(m.stats_disclaimer || '') ? null : el('span', { style: 'margin-left:auto' }, 'Fan project. Not affiliated with BioWare or EA.'),
    ].filter(Boolean));
  }

  // ---------- boot ----------
  async function boot() {
    try {
      const [model, profile] = await Promise.all([backend.invoke('get_model'), backend.invoke('default_profile')]);
      S.model = model;
      S.profile = profile;
      if (model.app_version) $('#app-version').textContent = ` · v${model.app_version}`;
      const firstWithSection = model.sections.map((s) => model.entries.find((e) => e.section === s.id)).find(Boolean);
      S.current = (firstWithSection || model.entries[0] || {}).key || null;
      bindRail();
      renderHeader();
      renderFooter();
      renderNav();
      renderMain();
      renderRailInputs();
      renderExport();
      await runEvaluate();
      refreshFolder();
      if (window.__TAURI__) checkUpdate(false);
    } catch (e) {
      document.body.replaceChildren(el('pre', { style: 'padding:24px;white-space:pre-wrap' }, 'N7 Training Program failed to start:\n' + errText(e)));
    }
  }

  // Close the sources popover on Escape or an outside click.
  document.addEventListener('keydown', (ev) => {
    if (ev.key !== 'Escape') return;
    const d = document.querySelector('.sources-pop[open]');
    if (d) { d.open = false; d.querySelector('summary').focus(); }
  });
  document.addEventListener('click', (ev) => {
    const d = document.querySelector('.sources-pop[open]');
    if (d && !d.contains(ev.target)) d.open = false;
  });

  // Test hook for screenshots / debugging.
  window.N7App = { state: S, goTo, applyPreset, render: () => { renderHeader(); renderNav(); renderMain(); renderEvaluation(); renderRailInputs(); } };

  boot();
})();
