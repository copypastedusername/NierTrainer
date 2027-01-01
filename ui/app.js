import { t, getLang, setLang } from './i18n.js';
import { icons } from './icons.js';

// ── IPC client ────────────────────────────────────────────────────────────────
let ipcSeq = 1;
const pending = new Map();

window.__nierIpcReply = (id, resp) => {
  const p = pending.get(id);
  if (!p) return;
  pending.delete(id);
  if (resp && resp.ok) p.resolve(resp.data);
  else p.reject(new Error((resp && resp.error) || 'IPC error'));
};

function ipc(method, params = {}) {
  return new Promise((resolve, reject) => {
    const id = ipcSeq++;
    pending.set(id, { resolve, reject });
    try {
      window.ipc.postMessage(JSON.stringify({ id, method, params }));
    } catch (e) {
      pending.delete(id);
      reject(e);
    }
  });
}

// ── State ─────────────────────────────────────────────────────────────────────
const TABS = [
  { id: 'controls', key: 'navControls' },
  { id: 'inventory', key: 'navInventory' },
  { id: 'teleports', key: 'navTeleports' },
  { id: 'saves', key: 'navSaves' },
  { id: 'settings', key: 'navSettings' },
];

const CATS = {
  controls: [
    { id: 'combat', key: 'secCombat' },
    { id: 'movement', key: 'secMovement' },
    { id: 'world', key: 'secWorld' },
    { id: 'arenas', key: 'secArenas' },
  ],
  inventory: [
    { id: 'recovery', key: 'arRecovery' },
    { id: 'buffs', key: 'arBuffs' },
    { id: 'materials', key: 'arMaterials' },
    { id: 'weapons', key: 'arWeapons' },
    { id: 'chips', key: 'arChips' },
    { id: 'pods', key: 'arPods' },
    { id: 'cosmetics', key: 'arCosmetics' },
    { id: 'story_key', key: 'arStoryKey' },
    { id: 'fish_junk', key: 'arFishJunk' },
    { id: 'records_misc', key: 'arRecords' },
    { id: 'bulk', key: 'arBulk' },
  ],
  teleports: [
    { id: 'all', key: 'tpAll' },
    { id: 'custom', key: 'tpCustom' },
    { id: 'locations', key: 'tpLocations' },
    { id: 'arenas', key: 'tpArenas' },
    { id: 'red_dots', key: 'tpRedDots' },
    { id: 'a_ending', key: 'tpAEnding' },
  ],
  saves: [
    { id: 'slots', key: 'svSlots' },
    { id: 'backups', key: 'svBackups' },
  ],
  settings: [
    { id: 'hotkeys', key: 'setHotkeys' },
    { id: 'general', key: 'setGeneral' },
    { id: 'diagnostics', key: 'setDiagnostics' },
  ],
};

const ui = {
  tab: 'controls',
  cat: {
    controls: 'combat',
    inventory: 'recovery',
    teleports: 'all',
    saves: 'slots',
    settings: 'general',
  },
  snap: null,
  inv: null,
  invScope: 'live',
  tp: null,
  search: { inv: '', tp: '', hk: '', craft: '' },
  invFilter: 'all',
  weaponKind: 'all',
  chipSub: 'owned',
  craftType: 0,
  craftLv: 8,
  craftCustom: false,
  craftWeight: 4,
  tpDrawer: false,
  tpForm: { name: '', x: '0', y: '0', z: '0' },
  confirmKey: null,
  confirmTimer: 0,
  maximized: false,
  lastToastId: 0,
  updateModalShown: false,
  modal: null,
  palQuery: '',
  palSel: 0,
  staggerNext: true,
  inspReveal: true,
  draggingSlider: false,
  hoverRailCat: null,
  lastSlotEditorKey: '',
};

const $ = (sel, root = document) => root.querySelector(sel);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const fmtNum = (n) => Number(n ?? 0).toLocaleString(getLang() === 'ru' ? 'ru-RU' : 'en-US');
const fmtPlay = (sec) => {
  const s = Math.max(0, Number(sec || 0));
  const h = Math.floor(s / 3600);
  const m = String(Math.floor((s % 3600) / 60)).padStart(2, '0');
  return t('svPlaytime', h, m);
};
const hair = '<span class="hairs"></span>';
const btnHtml = (label, attrs = '', cls = '') =>
  `<button class="btn wipe ${cls}" ${attrs}><span class="sq"></span><span>${esc(label)}</span>${hair}</button>`;
const patchById = (id) => (ui.snap?.patches || []).find((p) => p.id === id);
const hkName = (id) => {
  if (id === 'godmode') return t('godmode');
  const pk = 'p_' + id;
  if (t(pk) !== pk) return t(pk);
  const hk = 'hk_' + id;
  if (t(hk) !== hk) return t(hk);
  return id;
};

// ── Tooltip & Toast ───────────────────────────────────────────────────────────
const tipEl = $('#tip');
let tipTarget = null;

function positionTip(x, y) {
  const pad = 12;
  const r = tipEl.getBoundingClientRect();
  let left = x + 14;
  let top = y + 16;
  if (left + r.width > window.innerWidth - pad) left = Math.max(pad, x - r.width - 14);
  if (top + r.height > window.innerHeight - pad) top = Math.max(pad, y - r.height - 14);
  tipEl.style.left = `${left}px`;
  tipEl.style.top = `${top}px`;
}

document.addEventListener('pointerover', (e) => {
  const el = e.target.closest('[data-tip]');
  if (!el || !el.dataset.tip) {
    if (tipTarget) { tipTarget = null; tipEl.classList.remove('show'); }
    return;
  }
  tipTarget = el;
  tipEl.textContent = el.dataset.tip;
  tipEl.classList.add('show');
  positionTip(e.clientX, e.clientY);
});

document.addEventListener('pointermove', (e) => {
  if (tipTarget) positionTip(e.clientX, e.clientY);
});

document.addEventListener('pointerout', (e) => {
  if (tipTarget && !tipTarget.contains(e.relatedTarget)) {
    tipTarget = null;
    tipEl.classList.remove('show');
  }
});

function showToast(text, positive = true) {
  if (!text) return;
  const box = $('#toasts');
  const el = document.createElement('div');
  el.className = 'toast' + (positive ? '' : ' err');
  el.textContent = text;
  box.appendChild(el);
  while (box.children.length > 3) box.firstChild.remove();
  setTimeout(() => {
    el.classList.add('out');
    setTimeout(() => el.remove(), 170);
  }, 2600);
}

function flashEl(el) {
  if (!el) return;
  el.classList.remove('flash');
  void el.offsetWidth;
  el.classList.add('flash');
}

function setConfirm(key) {
  ui.confirmKey = key;
  clearTimeout(ui.confirmTimer);
  ui.confirmTimer = setTimeout(() => {
    if (ui.confirmKey === key) { ui.confirmKey = null; renderSheet(); }
  }, 3200);
}

// ── Snapshot push ─────────────────────────────────────────────────────────────
let invRefreshPending = false;
let invRefreshQueued = false;
async function refreshInv(forceScope) {
  if (invRefreshPending) { invRefreshQueued = true; return; }
  invRefreshPending = true;
  try {
    const scope = forceScope || (ui.snap?.slotEditor?.open ? 'slot' : 'live');
    ui.invScope = scope;
    ui.inv = await ipc('inv.get', { scope });
    if (ui.tab === 'inventory') { renderRail(); renderSheet(); renderInspector(); }
  } catch (_) {}
  invRefreshPending = false;
  if (invRefreshQueued) { invRefreshQueued = false; refreshInv(); }
}

async function refreshTp() {
  try {
    ui.tp = await ipc('tp.list');
    if (ui.tab === 'teleports' || (ui.tab === 'controls' && ui.cat.controls === 'arenas')) renderSheet();
  } catch (_) {}
}

function applySettings(s) {
  if (!s) return;
  const prevLang = getLang();
  if (s.lang && s.lang !== prevLang) setLang(s.lang);
  const scale = Number(s.uiScale || 1.0);
  document.documentElement.style.setProperty('--scale', String(scale));
  document.body.classList.toggle('reduced', !!s.reducedMotion);
}

window.__nierPushState = (snap) => {
  const prev = ui.snap;
  ui.snap = snap;
  applySettings(snap.settings);

  if (snap.toast && snap.toast.id && snap.toast.id !== ui.lastToastId) {
    ui.lastToastId = snap.toast.id;
    showToast(snap.toast.text, snap.toast.positive !== false);
  }
  if (snap.update && snap.update.state === 'available' && !ui.updateModalShown) {
    ui.updateModalShown = true;
    openUpdateModal();
  }

  const slotKey = `${snap.slotEditor?.open}:${snap.slotEditor?.slotIndex}:${snap.slotEditor?.dirty}`;
  const langChanged = prev?.settings?.lang !== snap.settings?.lang;
  const playerChanged = prev?.playerFound !== snap.playerFound || prev?.attached !== snap.attached;

  const prevSheetKey = prev ? JSON.stringify(
    ui.tab === 'controls'
      ? { p: prev.patches, g: prev.godmode, o: prev.oneHitKill, d: prev.damageMult, a: prev.autoTrial, t: prev.timeScale, f: prev.freeFlySpeed, at: prev.attached, pf: prev.playerFound }
      : ui.tab === 'saves'
        ? { sl: prev.slots, bk: prev.backups, se: prev.slotEditor }
        : ui.tab === 'settings'
          ? { s: prev.settings, hk: prev.hotkeys, cap: prev.capturingHotkey, u: prev.update, d: prev.diagnosticsReport }
          : null
  ) : '';
  const nextSheetKey = JSON.stringify(
    ui.tab === 'controls'
      ? { p: snap.patches, g: snap.godmode, o: snap.oneHitKill, d: snap.damageMult, a: snap.autoTrial, t: snap.timeScale, f: snap.freeFlySpeed, at: snap.attached, pf: snap.playerFound }
      : ui.tab === 'saves'
        ? { sl: snap.slots, bk: snap.backups, se: snap.slotEditor }
        : ui.tab === 'settings'
          ? { s: snap.settings, hk: snap.hotkeys, cap: snap.capturingHotkey, u: snap.update, d: snap.diagnosticsReport }
          : null
  );
  const prevInspKey = prev ? JSON.stringify({
    at: prev.attached, pid: prev.pid, pf: prev.playerFound, hp: prev.hp, mhp: prev.maxHp,
    lv: prev.level, exp: prev.exp, g: prev.funds, pos: prev.pos, ac: prev.activeCount,
    sl: prev.slots, bk: prev.backups, u: prev.update, s: prev.settings,
  }) : '';
  const nextInspKey = JSON.stringify({
    at: snap.attached, pid: snap.pid, pf: snap.playerFound, hp: snap.hp, mhp: snap.maxHp,
    lv: snap.level, exp: snap.exp, g: snap.funds, pos: snap.pos, ac: snap.activeCount,
    sl: snap.slots, bk: snap.backups, u: snap.update, s: snap.settings,
  });

  if (!prev || langChanged) {
    renderChrome();
    renderNav();
    renderRail();
    renderSheet();
    renderInspector();
    renderHintbar();
  } else {
    renderHintbar();
    if (!ui.draggingSlider && document.activeElement?.tagName !== 'INPUT') {
      if ((ui.tab === 'controls' || ui.tab === 'saves' || ui.tab === 'settings') && nextSheetKey !== prevSheetKey) {
        renderSheet();
      }
    }
    if (nextInspKey !== prevInspKey) renderInspector();
  }

  if (ui.tab === 'inventory' && (playerChanged || slotKey !== ui.lastSlotEditorKey || !ui.inv)) {
    ui.lastSlotEditorKey = slotKey;
    refreshInv();
  }
};

// ── Chrome & Navigation ───────────────────────────────────────────────────────
function renderChrome() {
  $('#brand').innerHTML = `${icons.emblem(13)}<b>${esc(t('brand'))}</b><span>${esc(t('brandSuffix'))}</span>`;
  $('#pal-open').innerHTML = `${icons.search()}<kbd>${esc(t('palTrigger'))}</kbd>`;
  const lang = getLang();
  $('#lang-seg').innerHTML = `<span class="thumb"></span>
    <button data-lang="en" class="${lang === 'en' ? 'on' : ''}">EN</button>
    <button data-lang="ru" class="${lang === 'ru' ? 'on' : ''}">RU</button>`;
  syncSegThumb($('#lang-seg'), true);
  $('#winbtns').innerHTML = `
    <button data-win="min" title="Minimize">${icons.min()}</button>
    <button data-win="max" title="Maximize">${ui.maximized ? icons.restore() : icons.max()}</button>
    <button data-win="close" class="close" title="Close">${icons.close()}</button>`;
}

function syncSegThumb(seg, instant = false) {
  if (!seg) return;
  const on = seg.querySelector('button.on');
  const th = seg.querySelector('.thumb');
  if (!on || !th) return;
  if (instant) th.style.transition = 'none';
  th.style.width = `${on.offsetWidth}px`;
  th.style.transform = `translateX(${on.offsetLeft}px)`;
  if (instant) {
    void th.offsetWidth;
    th.style.transition = '';
  }
}

function renderNav() {
  const nav = $('#nav');
  nav.innerHTML = TABS.map((tb) =>
    `<button class="navtab wipe ${ui.tab === tb.id ? 'active' : ''}" data-tab="${tb.id}">
      <span class="sq"></span><span>${esc(t(tb.key))}</span>${hair}
    </button>`
  ).join('') + '<span id="navbar-anchor"></span>';
  syncNavAnchor();
}

function syncNavAnchor() {
  const active = $('#nav .navtab.active');
  const bar = $('#navbar-anchor');
  if (!active || !bar) return;
  bar.style.width = `${active.offsetWidth}px`;
  bar.style.transform = `translateX(${active.offsetLeft}px)`;
}

function renderHeader() {
  const tb = TABS.find((x) => x.id === ui.tab);
  $('#h-title').textContent = t(tb.key);
  let sub = '';
  if (ui.tab === 'inventory' && ui.snap?.slotEditor?.open) {
    sub = t('scopeSlot', ui.snap.slotEditor.slotIndex + 1) + (ui.snap.slotEditor.dirty ? '  ' + t('unsavedTag') : '');
  } else if (ui.snap?.attached) {
    sub = t('statusConnected', ui.snap.pid);
  } else {
    sub = t('statusWaiting');
  }
  $('#h-sub').textContent = sub;
}

function renderRail() {
  renderHeader();
  const list = CATS[ui.tab] || [];
  const activeCat = ui.cat[ui.tab];
  const rail = $('#rail');
  rail.innerHTML = `<div id="rail-inner">
    <div id="pointer"><i></i></div>
    ${list.map((c) => {
      let cnt = '';
      if (ui.tab === 'inventory' && ui.inv && ui.inv.ready) {
        if (c.id === 'weapons') cnt = `${ui.inv.weapons.filter((w) => w.owned).length}/${ui.inv.weapons.length}`;
        else if (c.id === 'chips') cnt = String(ui.inv.chips.length);
        else if (c.id === 'pods') cnt = `${ui.inv.pods.filter((p) => p.owned).length}/${ui.inv.pods.length}`;
        else if (c.id !== 'bulk') cnt = String(ui.inv.items.filter((it) => it.category === c.id && it.qty > 0).length);
      }
      return `<button class="cat wipe ${activeCat === c.id ? 'active' : ''}" data-cat="${c.id}">
        <span class="sq"></span><span class="lbl">${esc(t(c.key))}</span>
        ${cnt ? `<span class="cnt">${esc(cnt)}</span>` : ''}${hair}
      </button>`;
    }).join('')}
  </div>`;
  syncPointer(activeCat);
}

function syncPointer(catId) {
  const ptr = $('#pointer');
  const btn = $(`#rail-inner .cat[data-cat="${catId}"]`) || $('#rail-inner .cat.active');
  if (!ptr || !btn) return;
  const y = btn.offsetTop + btn.offsetHeight / 2 - 8;
  ptr.style.transform = `translateY(${y}px)`;
}

function renderHintbar() {
  const s = ui.snap;
  let cls = 'dot';
  let txt = t('statusWaiting');
  if (s?.attached) {
    cls = s.playerFound ? 'dot ok' : 'dot';
    txt = s.playerFound ? t('statusConnected', s.pid) : t('statusNoPlayer');
  }
  $('#hintbar').innerHTML = `
    <div class="l"><span class="${cls}"></span><span>${esc(txt)}</span></div>
    <div class="r">
      <span><kbd class="key">Ctrl+K</kbd>${esc(t('hintPalette'))}</span>
      <span><kbd class="key">Ctrl+1–5</kbd>${esc(t('hintTabs'))}</span>
      <span><kbd class="key">Esc</kbd>${esc(t('hintClose'))}</span>
    </div>`;
}

function switchTab(id) {
  if (!TABS.some((x) => x.id === id)) return;
  ui.tab = id;
  ui.staggerNext = true;
  ui.inspReveal = true;
  ui.confirmKey = null;
  renderNav();
  renderRail();
  renderSheet();
  renderInspector();
  ipc('settings.update', { tab: id }).catch(() => {});
  if (id === 'inventory') refreshInv();
  if (id === 'teleports' || id === 'controls') refreshTp();
  if (id === 'saves') ipc('saves.refresh').catch(() => {});
}

function switchCat(catId) {
  ui.cat[ui.tab] = catId;
  ui.staggerNext = true;
  ui.inspReveal = true;
  ui.confirmKey = null;
  renderRail();
  renderSheet();
  renderInspector();
}

// ── Control builders ──────────────────────────────────────────────────────────
let stagIdx = 0;
const stagAttr = () => ui.staggerNext ? `style="--i:${Math.min(stagIdx++, 9)}"` : '';
const stagCls = () => ui.staggerNext ? ' stag' : '';

function switchRow(label, desc, on, disabled, dataAttr, tip = '') {
  const tipA = tip ? `data-tip="${esc(tip)}"` : '';
  return `<div class="row${disabled ? ' dim' : ''}${stagCls()}" ${stagAttr()} ${tipA}>
    <div class="txt"><div class="lab">${esc(label)}</div>${desc ? `<div class="desc">${esc(desc)}</div>` : ''}</div>
    <div class="ctl">
      ${disabled ? `<span class="pill">${esc(t('notInBuild'))}</span>` : ''}
      <button class="switch ${on ? 'on' : ''}" ${disabled ? 'disabled' : ''} ${dataAttr}><i></i></button>
    </div>
  </div>`;
}

function patchRow(id) {
  const p = patchById(id);
  const avail = p ? p.available : true;
  const on = p ? p.state === 'on' : false;
  const attached = !!ui.snap?.attached;
  const tip = !avail ? t('notInBuildTip') : '';
  return switchRow(t('p_' + id), t('p_' + id + '_h'), on, attached && !avail, `data-patch="${id}"`, tip);
}

function sliderHtml(id, val, min, max, step, fmt) {
  const pct = Math.max(0, Math.min(100, ((val - min) / (max - min)) * 100));
  return `<div class="slider" data-slider="${id}" data-min="${min}" data-max="${max}" data-step="${step}">
    <div class="track"></div><div class="fill" style="width:${pct}%"></div><div class="thumb" style="left:${pct}%"></div>
  </div><span class="val" data-slider-val="${id}">${esc(fmt(val))}</span>`;
}

// ── Sheet Renderers ───────────────────────────────────────────────────────────
function renderSheet() {
  stagIdx = 0;
  const body = $('#sheet-body');
  if (ui.tab === 'controls') body.innerHTML = renderControls();
  else if (ui.tab === 'inventory') body.innerHTML = renderInventory();
  else if (ui.tab === 'teleports') body.innerHTML = renderTeleports();
  else if (ui.tab === 'saves') body.innerHTML = renderSaves();
  else if (ui.tab === 'settings') body.innerHTML = renderSettings();
  ui.staggerNext = false;
  body.querySelectorAll('.seg').forEach((seg) => syncSegThumb(seg, true));
}

function renderControls() {
  const s = ui.snap || {};
  const cat = ui.cat.controls;
  let html = '';
  if (cat === 'combat') {
    html += `<div class="sec">${esc(t('secCombat'))}</div>`;
    const gmDesc = s.hasHp ? `HP ${s.hp} / ${s.maxHp}` : t('godmodeHint');
    html += switchRow(t('godmode'), gmDesc, !!s.godmode, s.attached && !s.godmodePatchAvailable, 'data-act="godmode"');
    html += switchRow(t('oneHit'), t('oneHitHint'), !!s.oneHitKill, s.attached && !s.damageAvailable, 'data-act="one_hit_kill"');
    const mults = [1, 2, 3, 4, 5, 10];
    html += `<div class="row${stagCls()}" ${stagAttr()}>
      <div class="txt"><div class="lab">${esc(t('damage'))}</div><div class="desc">${esc(t('damageHint'))}</div></div>
      <div class="ctl"><div class="seg" data-seg="damage_mult"><span class="thumb"></span>
        ${mults.map((m) => `<button data-val="${m}" class="${(s.damageMult || 1) === m ? 'on' : ''}">${m}×</button>`).join('')}
      </div></div></div>`;
    html += `<div class="row${stagCls()}" ${stagAttr()}>
      <div class="txt"><div class="lab">${esc(t('instantHeal'))}</div><div class="desc">${esc(t('instantHealHint'))}</div></div>
      <div class="ctl">${btnHtml(t('fullHp'), 'data-act="full_heal"', 'sm')}</div></div>`;
    html += patchRow('pod_cooldown');
    html += patchRow('inf_consumables');
    html += patchRow('inf_buffs');
    html += patchRow('a2_inf_berserk');
  } else if (cat === 'movement') {
    html += `<div class="sec">${esc(t('secMovement'))}</div>`;
    html += patchRow('double_jump');
    html += patchRow('air_dash');
    html += patchRow('free_fly');
    html += `<div class="row${stagCls()}" ${stagAttr()}>
      <div class="txt"><div class="lab">${esc(t('flySpeed'))}</div><div class="desc">${esc(t('flyHint'))}</div></div>
      <div class="ctl">${sliderHtml('fly_speed', s.freeFlySpeed ?? 12, 1, 50, 1, (v) => `${Math.round(v)} m/s`)}</div></div>`;
    html += patchRow('no_collision');
    html += patchRow('fast_drown_warp');
    html += patchRow('keep_slow_walk');
  } else if (cat === 'world') {
    html += `<div class="sec">${esc(t('secWorld'))}</div>`;
    html += `<div class="row${stagCls()}" ${stagAttr()}>
      <div class="txt"><div class="lab">${esc(t('timeScale'))}</div><div class="desc">${esc(t('timeScaleHint'))}</div></div>
      <div class="ctl">
        ${sliderHtml('time_scale', s.timeScale ?? 1, 0.1, 5.0, 0.05, (v) => `${Number(v).toFixed(2)}×`)}
        ${btnHtml(t('reset'), 'data-act="time_reset"', 'sm')}
      </div></div>`;
    html += patchRow('save_anywhere');
    html += patchRow('menu_anywhere');
    html += patchRow('pascal_ai');
  } else if (cat === 'arenas') {
    html += `<div class="sec">${esc(t('secArenas'))}</div>`;
    html += `<div class="row${stagCls()}" ${stagAttr()}>
      <div class="txt"><div class="lab">${esc(t('killWave'))}</div><div class="desc">${esc(t('killWaveHint'))}</div></div>
      <div class="ctl">${btnHtml(t('use'), 'data-act="kill_wave"', 'sm')}</div></div>`;
    html += switchRow(t('autoTrial'), t('autoTrialHint'), !!s.autoTrial, s.attached && !s.trialAvailable, 'data-act="auto_trial"');
    html += `<div class="row${stagCls()}" ${stagAttr()}>
      <div class="txt"><div class="lab">${esc(t('killAll'))}</div><div class="desc">${esc(t('killAllHint'))}</div></div>
      <div class="ctl">${btnHtml(t('use'), 'data-act="kill_all"', 'sm')}</div></div>`;
    const arenas = ui.tp?.arenas || [];
    if (arenas.length) {
      html += `<div class="sec">${esc(t('arenaWarps'))}</div>`;
      const ru = getLang() === 'ru';
      arenas.forEach((w, idx) => {
        html += `<div class="row${stagCls()}" ${stagAttr()}>
          <div class="txt"><div class="lab">${esc(ru ? w.ru : w.en)}</div><div class="desc">${esc(ru ? w.hintRu : w.hintEn)}</div></div>
          <div class="ctl">${btnHtml(t('warp'), `data-warp-arena="${idx}"`, 'sm')}</div></div>`;
      });
    }
  }
  return html;
}

function renderSlotBanner() {
  const ed = ui.snap?.slotEditor;
  if (!ed?.open) return '';
  return `<div class="slot-banner">
    <span class="pill ok">${esc(t('scopeSlot', ed.slotIndex + 1))}</span>
    ${ed.dirty ? `<span class="pill warn">${esc(t('unsavedTag'))}</span>` : ''}
    <label style="font-size:12px;color:var(--ink-muted)">${esc(t('svEditorName'))}</label>
    <input class="input" id="slot-name-inp" value="${esc(ed.name || '')}">
    <span style="flex:1"></span>
    ${btnHtml(t('svWriteSlot', ed.slotIndex + 1), 'data-act="slot_write"', 'sm')}
    ${btnHtml(t('svDiscard'), 'data-act="slot_discard"', 'sm danger')}
  </div>`;
}

function renderInventory() {
  const inv = ui.inv;
  let html = renderSlotBanner();
  if (!inv || !inv.ready) {
    return html + `<div class="empty">
      <p style="margin-bottom:14px">${esc(t('arNoSave'))}</p>
      ${btnHtml(t('arGoSaves'), 'data-goto="saves"')}
    </div>`;
  }
  const cat = ui.cat.inventory;
  const ru = getLang() === 'ru';
  const q = ui.search.inv.trim().toLowerCase();

  if (cat === 'bulk') {
    html += `<div class="sec">${esc(t('arBulk'))}</div>`;
    const kits = [
      ['materials', 'arBulkMat'],
      ['consumables', 'arBulkRec'],
      ['chips', 'arBulkChips'],
      ['pods', 'arBulkPods'],
      ['cosmetics', 'arBulkCosmetics'],
    ];
    kits.forEach(([k, key]) => {
      html += `<div class="row${stagCls()}" ${stagAttr()}>
        <div class="txt"><div class="lab">${esc(t(key))}</div></div>
        <div class="ctl">${btnHtml(t('arGive'), `data-kit="${k}"`, 'sm')}</div></div>`;
    });
    return html;
  }

  if (cat === 'weapons') {
    const kinds = [
      ['all', 'arAll'], ['small_sword', 'wkSmallSword'], ['large_sword', 'wkLargeSword'],
      ['spear', 'wkSpear'], ['combat_bracers', 'wkBracers'], ['special', 'wkSpecial'],
    ];
    const rows = inv.weapons.filter((w) => {
      if (ui.weaponKind !== 'all' && w.kind !== ui.weaponKind) return false;
      if (q && !(w.nameEn.toLowerCase().includes(q) || w.nameRu.toLowerCase().includes(q))) return false;
      return true;
    });
    html += `<div class="searchbar">
      <input class="input" data-search="inv" placeholder="${esc(t('search'))}" value="${esc(ui.search.inv)}">
      ${btnHtml(t('arUnlockAll'), 'data-act="unlock_all_weapons"', 'sm')}
      ${btnHtml(t('arMaxAll'), 'data-act="max_all_weapons"', 'sm')}
    </div>
    <div class="subtabs"><div class="seg" data-seg="wkind"><span class="thumb"></span>
      ${kinds.map(([k, key]) => `<button data-val="${k}" class="${ui.weaponKind === k ? 'on' : ''}">${esc(t(key))}</button>`).join('')}
    </div></div>`;
    html += `<div class="tbl-wrap"><div class="tbl" style="--cols:1fr 90px 156px">
      <div class="thead"><span>${esc(t('arColWeapon'))}</span><span>${esc(t('arColStatus'))}</span><span class="r">${esc(t('arColLevel'))}</span></div>
      ${rows.length ? rows.map((w) => `<div class="trow${stagCls()}" ${stagAttr()}>
        <span class="c">${esc(ru ? w.nameRu : w.nameEn)}</span>
        <span class="c"><span class="pill ${w.owned ? 'ok' : ''}">${esc(w.owned ? t('arOwned') : t('arLocked'))}</span></span>
        <span class="acts">${w.owned
          ? `<div class="seg" data-wlv-id="${w.id}" data-wlv-slot="${w.slot}"><span class="thumb"></span>${[1, 2, 3, 4].map((lv) => `<button data-lv="${lv}" class="${w.level === lv ? 'on' : ''}">${lv}</button>`).join('')}</div>`
          : btnHtml(t('arUnlock'), `data-unlock-w="${w.id}"`, 'sm')}</span>
      </div>`).join('') : `<div class="empty">${esc(t('arEmpty'))}</div>`}
    </div></div>`;
    return html;
  }

  if (cat === 'chips') {
    const chips = inv.chips || [];
    html += `<div class="subtabs">
      <div class="seg" data-seg="chipsub"><span class="thumb"></span>
        <button data-val="owned" class="${ui.chipSub === 'owned' ? 'on' : ''}">${esc(t('arChipOwnedTab', chips.length))}</button>
        <button data-val="crafter" class="${ui.chipSub === 'crafter' ? 'on' : ''}">${esc(t('arChipCrafterTab'))}</button>
      </div>
      <span class="val muted" style="min-width:auto">${esc(t('arChipStorage', inv.chipsUsed ?? chips.length, inv.chipSlotsMax ?? 300))}</span>
      <span class="val muted" style="min-width:auto">${esc(t('arChipMemory', inv.chipCapacity ?? 40))}</span>
      <span style="flex:1"></span>
      ${(inv.chipCapacity ?? 0) >= 128
        ? `<span class="pill ok">${esc(t('arChipStorageOk'))}</span>`
        : btnHtml(t('arUnlock128'), 'data-act="chip_unlock_128"', 'sm')}
    </div>`;

    if (ui.chipSub === 'crafter') {
      return html + renderChipCrafter(inv);
    }

    const filtered = chips.filter((c) => !q || c.nameEn.toLowerCase().includes(q) || c.nameRu.toLowerCase().includes(q));
    html += `<div class="searchbar">
      <input class="input" data-search="inv" placeholder="${esc(t('search'))}" value="${esc(ui.search.inv)}">
      ${btnHtml(t('arChipAddAll'), 'data-act="chip_add_all"', 'sm')}
    </div>
    <div class="tbl-wrap"><div class="tbl" style="--cols:1fr 50px 56px 56px 158px">
      <div class="thead">
        <span>${esc(t('arChipColName'))}</span><span>${esc(t('arChipColLv'))}</span>
        <span>${esc(t('arChipColCost'))}</span><span>${esc(t('arChipColSet'))}</span>
        <span class="r">${esc(t('arColActions'))}</span>
      </div>
      ${filtered.length ? filtered.map((c) => {
        const canOpt = c.weight > c.minWeight;
        const optHtml = canOpt
          ? btnHtml(t('arChipMinBtn', c.minWeight), `data-chip-min="${c.slot}" data-tip="${esc(t('arChipOptTip', c.weight, c.minWeight))}"`, 'sm')
          : `<span class="chip-min-lbl" data-tip="${esc(t('arChipAlreadyMin', c.weight))}">${esc(t('arChipMinLbl'))}</span>`;
        const delKey = `chipdel:${c.slot}`;
        const confirming = ui.confirmKey === delKey;
        const delTip = c.equipped ? `data-tip="${esc(t('arChipDelEquippedTip'))}"` : '';
        return `<div class="trow${stagCls()}" ${stagAttr()}>
          <span class="c">${esc(ru ? c.nameRu : c.nameEn)}</span>
          <span class="c mono">${c.hasLevels ? `+${c.level}` : '—'}</span>
          <span class="c mono">${c.weight}</span>
          <span class="c mono">${esc(c.sets || '—')}</span>
          <span class="acts">${optHtml}${btnHtml(confirming ? t('sure') : t('arChipDel'), `data-chip-del="${c.slot}" data-equipped="${c.equipped ? 1 : 0}" ${delTip}`, 'sm danger')}</span>
        </div>`;
      }).join('') : `<div class="empty">${esc(t('arEmpty'))}</div>`}
    </div></div>`;
    return html;
  }

  if (cat === 'pods') {
    const live = ui.invScope === 'live' && !!ui.snap?.attached;
    html += `<div class="sec">${esc(t('arPodLevels'))}</div>`;
    if (!live) html += `<div class="note">${esc(t('arPodLiveOnly'))}</div>`;
    ['A', 'B', 'C'].forEach((letter, idx) => {
      const lv = (inv.podLevels && inv.podLevels[idx]) || 1;
      html += `<div class="row${live ? '' : ' dim'}${stagCls()}" ${stagAttr()}>
        <div class="txt"><div class="lab">Pod ${letter}</div></div>
        <div class="ctl"><div class="seg" data-pod-lv="${idx}"><span class="thumb"></span>
          ${[1, 2, 3, 4].map((n) => `<button data-lv="${n}" class="${lv === n ? 'on' : ''}" ${live ? '' : 'disabled'}>Lv ${n}</button>`).join('')}
        </div></div></div>`;
    });
    html += `<div class="sec"><span>${esc(t('arPodPrograms'))}</span>${btnHtml(t('arUnlockAllPods'), 'data-act="unlock_all_pods"', 'sm')}</div>`;
    html += `<div class="tbl-wrap"><div class="tbl" style="--cols:1fr 90px 100px">
      <div class="thead"><span>${esc(t('arPodColProgram'))}</span><span>${esc(t('arColStatus'))}</span><span class="r">${esc(t('arColActions'))}</span></div>
      ${(inv.pods || []).map((p) => `<div class="trow${stagCls()}" ${stagAttr()}>
        <span class="c">${esc(ru ? p.nameRu : p.nameEn)}</span>
        <span class="c"><span class="pill ${p.owned ? 'ok' : ''}">${esc(p.owned ? t('arOwned') : t('arLocked'))}</span></span>
        <span class="acts">${p.owned ? '' : btnHtml(t('arUnlock'), `data-pod-prog="${p.index}"`, 'sm')}</span>
      </div>`).join('')}
    </div></div>`;
    return html;
  }

  // Standard item categories
  const items = (inv.items || []).filter((it) => {
    if (it.category !== cat) return false;
    if (ui.invFilter === 'held' && it.qty <= 0) return false;
    if (ui.invFilter === 'missing' && it.qty > 0) return false;
    if (q && !(it.nameEn.toLowerCase().includes(q) || it.nameRu.toLowerCase().includes(q) || String(it.id).includes(q))) return false;
    return true;
  });
  const isCosm = cat === 'cosmetics';
  const giveAllLbl = isCosm ? t('arGiveAll') : t('arGiveAll99');
  html += `<div class="searchbar">
    <input class="input" data-search="inv" placeholder="${esc(t('search'))}" value="${esc(ui.search.inv)}">
    <div class="seg" data-seg="invfilter"><span class="thumb"></span>
      <button data-val="all" class="${ui.invFilter === 'all' ? 'on' : ''}">${esc(t('arAll'))}</button>
      <button data-val="held" class="${ui.invFilter === 'held' ? 'on' : ''}">${esc(t('arHeld'))}</button>
      <button data-val="missing" class="${ui.invFilter === 'missing' ? 'on' : ''}">${esc(t('arMissing'))}</button>
    </div>
    ${cat !== 'story_key' ? btnHtml(giveAllLbl, `data-give-cat="${cat}"`, 'sm') : ''}
  </div>`;
  if (isCosm) html += `<div class="note">${esc(t('arCosmeticsHint'))}</div>`;
  html += `<div class="tbl-wrap"><div class="tbl" style="--cols:1fr 56px 56px 146px">
    <div class="thead"><span>${esc(t('arColItem'))}</span><span>${esc(t('arColId'))}</span><span>${esc(t('arColQty'))}</span><span class="r">${esc(t('arColActions'))}</span></div>
    ${items.length ? items.map((it) => {
      const name = ru ? it.nameRu : it.nameEn;
      const tip = it.risky ? `data-tip="${esc(t('arStoryWarnTip'))}"` : '';
      return `<div class="trow${it.risky ? ' warnrow' : ''}${stagCls()}" ${stagAttr()} ${tip}>
        <span class="c">${esc(name)}</span>
        <span class="c mono">${it.id}</span>
        <span class="c mono">${it.qty}</span>
        <span class="acts">
          ${btnHtml(isCosm ? t('arGive') : '+99', `data-item-set="${it.id}" data-qty="${isCosm ? 1 : 99}" data-risky="${it.risky ? 1 : 0}" data-name="${esc(name)}"`, 'sm')}
          ${it.qty > 0 ? btnHtml(t('arRemove'), `data-item-set="${it.id}" data-qty="0"`, 'sm danger') : ''}
        </span>
      </div>`;
    }).join('') : `<div class="empty">${esc(t('arEmpty'))}</div>`}
  </div></div>`;
  return html;
}

function renderChipCrafter(inv) {
  const types = inv.chipTypes || [];
  const ru = getLang() === 'ru';
  const cq = ui.search.craft.trim().toLowerCase();
  const list = types.filter((ct) => !cq || ct.nameEn.toLowerCase().includes(cq) || ct.nameRu.toLowerCase().includes(cq));
  const sel = types[ui.craftType] || types[0];
  const minW = sel ? sel.minWeight : 4;
  if (!ui.craftCustom) ui.craftWeight = minW;

  return `<div class="sec">${esc(t('arChipCrafter'))}</div>
    <div style="padding:10px 0">
      <input class="input" style="width:100%" data-search="craft" placeholder="${esc(t('arChipSearchTypes'))}" value="${esc(ui.search.craft)}">
      <div class="crafter-list">
        ${list.map((ct) => `<button class="crafter-opt ${ct.index === ui.craftType ? 'sel' : ''}" data-craft-type="${ct.index}">
          <span>${esc(ru ? ct.nameRu : ct.nameEn)}</span><span class="mono">♦ ${ct.minWeight}</span>
        </button>`).join('')}
      </div>
      ${sel?.hasLevels ? `<div class="row"><div class="txt"><div class="lab">${esc(t('arChipColLv'))}</div></div>
        <div class="ctl"><div class="seg" data-seg="craftlv"><span class="thumb"></span>
          ${[0, 1, 2, 3, 4, 5, 6, 7, 8].map((lv) => `<button data-val="${lv}" class="${ui.craftLv === lv ? 'on' : ''}">+${lv}</button>`).join('')}
        </div></div></div>` : ''}
      <div class="row"><div class="txt"><div class="lab">${esc(t('arChipCost'))}</div></div>
        <div class="ctl">
          <div class="seg" data-seg="craftmode"><span class="thumb"></span>
            <button data-val="diamond" class="${!ui.craftCustom ? 'on' : ''}">${esc(t('arChipDiamond', minW))}</button>
            <button data-val="custom" class="${ui.craftCustom ? 'on' : ''}">${esc(t('arChipCustom'))}</button>
          </div>
          ${ui.craftCustom ? `<input class="input mono" id="craft-w-inp" type="number" min="1" max="99" style="width:64px" value="${ui.craftWeight}">` : ''}
        </div></div>
      <div class="note">${esc(t('arChipOsNote'))}</div>
      <div style="display:flex;gap:10px;padding-top:4px">
        ${btnHtml(t('arChipAdd'), 'data-act="chip_add"')}
        ${btnHtml(t('arChipAddAll'), 'data-act="chip_add_all"')}
      </div>
    </div>`;
}

function renderTeleports() {
  const cat = ui.cat.teleports;
  const ru = getLang() === 'ru';
  const tp = ui.tp || { locations: [], arenas: [], redDots: [], aEnding: [], custom: [] };
  const q = ui.search.tp.trim().toLowerCase();
  let html = '';

  if (cat === 'red_dots' || cat === 'a_ending') {
    html += `<div class="warn-banner">${esc(t('tpAreaWarn'))}</div>`;
  }

  html += `<div class="searchbar">
    <input class="input" data-search="tp" placeholder="${esc(t('tpSearch'))}" value="${esc(ui.search.tp)}">
    ${btnHtml(ui.tpDrawer ? t('tpDrawerHide') : t('tpDrawerToggle'), 'data-act="tp_drawer"', 'sm')}
  </div>`;

  if (ui.tpDrawer) {
    html += `<div class="form-grid">
      <input class="input" id="tp-name" placeholder="${esc(t('tpName'))}" value="${esc(ui.tpForm.name)}">
      <input class="input mono" id="tp-x" placeholder="X" value="${esc(ui.tpForm.x)}">
      <input class="input mono" id="tp-y" placeholder="Y" value="${esc(ui.tpForm.y)}">
      <input class="input mono" id="tp-z" placeholder="Z" value="${esc(ui.tpForm.z)}">
    </div>
    <div class="form-actions">
      ${btnHtml(t('tpUseCurrent'), 'data-act="tp_use_cur"', 'sm')}
      ${btnHtml(t('tpSave'), 'data-act="tp_save_wp"', 'sm')}
      ${btnHtml(t('tpGoXyz'), 'data-act="tp_go_xyz"', 'sm')}
    </div>`;
  }

  const rows = [];
  const pushWarps = (arr, areaTag) => arr.forEach((w) => rows.push({
    name: ru ? w.ru : w.en,
    area: (ru ? w.hintRu : w.hintEn) || areaTag,
    pos: w.pos,
    customIdx: -1,
  }));
  const pushCustom = () => (tp.custom || []).forEach((w, idx) => rows.push({
    name: w.name,
    area: w.createdAt || 'Custom',
    pos: { x: w.x, y: w.y, z: w.z },
    customIdx: idx,
  }));

  if (cat === 'all') { pushCustom(); pushWarps(tp.locations, t('tpLocations')); pushWarps(tp.arenas, t('tpArenas')); pushWarps(tp.redDots, t('tpRedDots')); pushWarps(tp.aEnding, t('tpAEnding')); }
  else if (cat === 'custom') pushCustom();
  else if (cat === 'locations') pushWarps(tp.locations, t('tpLocations'));
  else if (cat === 'arenas') pushWarps(tp.arenas, t('tpArenas'));
  else if (cat === 'red_dots') pushWarps(tp.redDots, t('tpRedDots'));
  else if (cat === 'a_ending') pushWarps(tp.aEnding, t('tpAEnding'));

  const filtered = rows.filter((r) => !q || r.name.toLowerCase().includes(q) || r.area.toLowerCase().includes(q));
  if (cat === 'custom' && !rows.length) {
    return html + `<div class="empty">${esc(t('tpEmptyCustom'))}</div>`;
  }
  html += `<div class="tbl-wrap"><div class="tbl" style="--cols:1.2fr 1fr 142px">
    <div class="thead"><span>${esc(t('tpColName'))}</span><span>${esc(t('tpColArea'))}</span><span class="r">${esc(t('tpColActions'))}</span></div>
    ${filtered.length ? filtered.map((r) => {
      const delKey = `wpdel:${r.customIdx}`;
      const conf = ui.confirmKey === delKey;
      return `<div class="trow${stagCls()}" ${stagAttr()}>
        <span class="c">${esc(r.name)}</span>
        <span class="c" style="color:var(--ink-muted)">${esc(r.area)}</span>
        <span class="acts">
          ${btnHtml(t('warp'), `data-warp-x="${r.pos.x}" data-warp-y="${r.pos.y}" data-warp-z="${r.pos.z}" data-warp-name="${esc(r.name)}"`, 'sm')}
          ${r.customIdx >= 0 ? btnHtml(conf ? t('sure') : t('del'), `data-wp-del="${r.customIdx}" data-tip="${esc(t('tpDeleteTip'))}"`, 'sm danger') : ''}
        </span>
      </div>`;
    }).join('') : `<div class="empty">${esc(t('tpEmpty'))}</div>`}
  </div></div>`;
  return html;
}

function renderSaves() {
  const s = ui.snap || {};
  const cat = ui.cat.saves;
  let html = renderSlotBanner();
  if (cat === 'slots') {
    html += `<div class="sec"><span>${esc(t('svSlots'))}</span><span style="display:flex;gap:8px">
      ${btnHtml(t('svBackupNow'), 'data-act="backup_now"', 'sm')}
      ${btnHtml(t('svOpenFolder'), 'data-act="open_saves_dir"', 'sm')}
    </span></div>`;
    const slots = s.slots || [0, 1, 2].map((i) => ({ index: i, exists: false }));
    slots.forEach((sl) => {
      html += `<div class="slot-card-row${stagCls()}" ${stagAttr()}>
        <div class="meta">
          <div class="title"><span>${esc(t('svSlotN', sl.index + 1))}</span>
            ${sl.exists ? `<span class="pill ok">${esc(sl.name || '—')}</span>` : `<span class="pill">${esc(t('svEmpty'))}</span>`}
          </div>
          ${sl.exists ? `<div class="sub">
            <span>${esc(t('svPlaytimeLabel'))}: <b class="mono">${esc(fmtPlay(sl.playSeconds))}</b></span>
            <span>${esc(t('svFundsLabel'))}: <b class="mono">${esc(fmtNum(sl.money))} G</b></span>
            <span>${esc(t('svSavedLabel'))}: <b class="mono">${esc(sl.savedAt || '—')}</b></span>
          </div>` : ''}
        </div>
        <div>${sl.exists ? btnHtml(t('svEditSlot'), `data-edit-slot="${sl.index}"`, 'sm') : ''}</div>
      </div>`;
    });
    html += `<div class="note">${esc(t('svNote'))}</div>`;
  } else {
    const bks = s.backups || [];
    html += `<div class="sec"><span>${esc(t('svTimeline'))}</span>${btnHtml(t('svBackupNow'), 'data-act="backup_now"', 'sm')}</div>`;
    if (!bks.length) {
      html += `<div class="empty"><p style="margin-bottom:12px">${esc(t('svNoBackups'))}</p>${btnHtml(t('svCreateFirst'), 'data-act="backup_now"')}</div>`;
    } else {
      const kindMap = { manual: 'svKindManual', auto: 'svKindAuto', before_restore: 'svKindBeforeRestore', before_edit: 'svKindBeforeEdit' };
      bks.forEach((b) => {
        const rk = `bkrest:${b.id}`;
        const dk = `bkdel:${b.id}`;
        const names = (b.slots || []).filter((x) => x.exists).map((x) => `S${x.index + 1}: ${x.name}`).join(' · ');
        html += `<div class="slot-card-row${stagCls()}" ${stagAttr()}>
          <div class="meta">
            <div class="title"><span class="mono">${esc(b.when || b.id)}</span><span class="pill">${esc(t(kindMap[b.kind] || 'svKindManual'))}</span></div>
            <div class="sub"><span>${esc(names || t('svEmpty'))}</span></div>
          </div>
          <div style="display:flex;gap:8px">
            ${btnHtml(ui.confirmKey === rk ? t('sure') : t('svRestore'), `data-bk-restore="${esc(b.id)}"`, 'sm')}
            ${btnHtml(ui.confirmKey === dk ? t('sure') : t('del'), `data-bk-del="${esc(b.id)}"`, 'sm danger')}
          </div>
        </div>`;
      });
    }
  }
  return html;
}

function renderSettings() {
  const s = ui.snap || {};
  const set = s.settings || {};
  const upd = s.update || {};
  const cat = ui.cat.settings;
  let html = '';

  if (cat === 'hotkeys') {
    const q = ui.search.hk.trim().toLowerCase();
    const list = (s.hotkeys || []).filter((h) => !q || hkName(h.id).toLowerCase().includes(q) || (h.label || '').toLowerCase().includes(q));
    const rk = 'hkreset';
    html += `<div class="searchbar">
      <input class="input" data-search="hk" placeholder="${esc(t('setHotkeySearch'))}" value="${esc(ui.search.hk)}">
      ${btnHtml(ui.confirmKey === rk ? t('setResetSure') : t('setResetDefaults'), 'data-act="hk_reset"', 'sm danger')}
    </div>`;
    list.forEach((h) => {
      const cap = !!h.capturing;
      const confTip = h.conflictWith ? `data-tip="${esc(t('setConflict', hkName(h.conflictWith)))}"` : '';
      html += `<div class="row${stagCls()}" ${stagAttr()}>
        <div class="txt"><div class="lab">${esc(hkName(h.id))}</div></div>
        <div class="ctl">
          <button class="btn wipe sm hk-key${cap ? ' cap' : ''}${h.conflictWith ? ' conflict' : ''}" data-hk-cap="${h.id}" ${confTip}>
            <span>${esc(cap ? t('setPressKey') : (h.label || '—'))}</span>${hair}
          </button>
          ${h.vk ? `<button class="btn wipe sm" data-hk-clear="${h.id}" title="Clear"><span>×</span>${hair}</button>` : ''}
        </div>
      </div>`;
    });
    return html;
  }

  if (cat === 'general') {
    const scales = [0.9, 1.0, 1.15, 1.3];
    const curScale = Number(set.uiScale || 1.0);
    html += `<div class="sec">${esc(t('setPreferences'))}</div>`;
    html += `<div class="row${stagCls()}" ${stagAttr()}>
      <div class="txt"><div class="lab">${esc(t('setUiScale'))}</div><div class="desc">${esc(t('setUiScaleHint'))}</div></div>
      <div class="ctl"><div class="seg" data-seg="uiscale"><span class="thumb"></span>
        ${scales.map((sc) => `<button data-val="${sc}" class="${Math.abs(curScale - sc) < 0.03 ? 'on' : ''}">${Math.round(sc * 100)}%</button>`).join('')}
      </div></div></div>`;
    html += `<div class="row${stagCls()}" ${stagAttr()}>
      <div class="txt"><div class="lab">${esc(t('setLanguage'))}</div><div class="desc">${esc(t('setLanguageHint'))}</div></div>
      <div class="ctl"><div class="seg" data-seg="lang"><span class="thumb"></span>
        <button data-val="en" class="${getLang() === 'en' ? 'on' : ''}">EN</button>
        <button data-val="ru" class="${getLang() === 'ru' ? 'on' : ''}">RU</button>
      </div></div></div>`;
    html += switchRow(t('setReducedMotion'), t('setReducedMotionHint'), !!set.reducedMotion, false, 'data-set="reducedMotion"');
    html += switchRow(t('setSound'), t('setSoundHint'), set.sound !== false, false, 'data-set="sound"');
    html += switchRow(t('setCheckUpdates'), t('setCheckUpdatesHint'), set.checkUpdates !== false, false, 'data-set="checkUpdates"');
    const cdDesc = set.crashWatchActive ? t('crashDumpsActive', set.crashDumpsCount || 0) : t('setCrashDumpsHint');
    html += switchRow(t('setCrashDumps'), cdDesc, !!set.crashDumps, false, 'data-set="crashDumps"');

    const fullSha = upd.buildCommit || 'unknown';
    const shortSha = fullSha.length > 12 ? fullSha.slice(0, 12) : fullSha;
    let updStatus = '';
    if (upd.state === 'checking') updStatus = t('setChecking');
    else if (upd.state === 'up_to_date') updStatus = t('setUpToDate');
    else if (upd.state === 'available') updStatus = t('setUpdateAvailable', upd.latest || '');
    else if (upd.state === 'downloading') updStatus = t('setDownloading');
    else if (upd.state === 'failed') updStatus = t('setCheckFailed', upd.error || '');

    html += `<div class="sec">${esc(t('setUpdates'))}</div>
      <div class="row${stagCls()}" ${stagAttr()}><div class="txt"><div class="lab">${esc(t('setVersion'))}</div></div><div class="ctl"><span class="val">${esc(upd.version || '1.0.0')}</span></div></div>
      <div class="row${stagCls()}" ${stagAttr()}>
        <div class="txt"><div class="lab">${esc(t('setBuildCommit'))}</div></div>
        <div class="ctl"><button class="btn wipe sm mono" data-copy="${esc(fullSha)}" data-copy-msg="setCommitCopied" data-tip="${esc(fullSha)}"><span>${esc(shortSha)}</span>${hair}</button></div>
      </div>
      <div class="row${stagCls()}" ${stagAttr()}>
        <div class="txt"><div class="lab">${esc(t('setCheckNow'))}</div>${updStatus ? `<div class="desc">${esc(updStatus)}</div>` : ''}</div>
        <div class="ctl">
          ${upd.state === 'available'
            ? btnHtml(t('setUpdateButton'), 'data-act="upd_download"', 'sm')
            : btnHtml(upd.state === 'checking' ? t('setChecking') : t('setCheck'), 'data-act="upd_check"', 'sm')}
        </div>
      </div>
      <div class="note">${esc(t('setInsertHint'))}</div>`;
    return html;
  }

  // Diagnostics
  html += `<div class="sec"><span>${esc(t('setDiagnostics'))}</span>${btnHtml(t('setCopyReport'), 'data-act="diag_copy"', 'sm')}</div>`;
  if (!s.attached) {
    return html + `<div class="empty">${esc(t('setDiagEmpty'))}</div>`;
  }
  const diags = s.diagnostics || [];
  html += `<div class="tbl-wrap"><div class="tbl" style="--cols:1.2fr 78px 66px 86px 1fr">
    <div class="thead"><span>${esc(t('setDiagName'))}</span><span>${esc(t('setDiagCat'))}</span><span>${esc(t('setDiagStatus'))}</span><span>${esc(t('diagRva'))}</span><span>${esc(t('setDiagDetail'))}</span></div>
    ${diags.map((d) => `<div class="trow${stagCls()}" ${stagAttr()}>
      <span class="c">${esc(d.name)}</span>
      <span class="c" style="color:var(--ink-muted)">${esc(d.category)}</span>
      <span class="c"><span class="pill ${d.state === 'MISSING' ? 'bad' : d.state === 'ON' ? 'ok' : ''}">${esc(d.state)}</span></span>
      <span class="c mono">${esc(d.rva || '—')}</span>
      <span class="c" style="color:var(--ink-muted)">${esc(d.detail || '')}</span>
    </div>`).join('')}
  </div></div>`;
  return html;
}

// ── Right Inspector ───────────────────────────────────────────────────────────
function renderInspector() {
  const s = ui.snap || {};
  let title = t('inspStatus');
  let body = '';

  if (ui.tab === 'controls') {
    title = t('inspStatus');
    const hpPct = s.hasHp && s.maxHp > 0 ? Math.min(100, (s.hp / s.maxHp) * 100) : 0;
    const active = [];
    if (s.godmode) active.push(t('godmode'));
    if (s.oneHitKill) active.push(t('oneHit'));
    if ((s.damageMult || 1) > 1) active.push(`×${s.damageMult}`);
    if (s.autoTrial) active.push(t('autoTrial'));
    (s.patches || []).forEach((p) => { if (p.state === 'on' && p.id !== 'godmode') active.push(t('p_' + p.id)); });
    body = `
      <div class="kv"><span>${esc(t('setProcess'))}</span><span class="v">${esc(s.attached ? `PID ${s.pid}` : '—')}</span></div>
      <div class="insp-sec">${esc(t('inspVitals'))}</div>
      <div class="kv"><span>${esc(t('hp'))}</span><span class="v">${s.hasHp ? `${s.hp} / ${s.maxHp}` : '—'}</span></div>
      <div class="bar"><i style="width:${hpPct}%"></i></div>
      <div class="kv"><span>${esc(t('inspFunds'))}</span><span class="v">${s.hasFunds ? `${fmtNum(s.funds)} G` : '—'}</span></div>
      <div class="kv"><span>${esc(t('inspPosition'))}</span><span class="v">${s.hasPos ? `${s.pos.x.toFixed(0)}, ${s.pos.y.toFixed(0)}, ${s.pos.z.toFixed(0)}` : '—'}</span></div>
      <div class="insp-sec">${esc(t('activeOverrides'))}</div>
      ${active.length
        ? active.slice(0, 6).map((a) => `<div class="kv"><span style="color:var(--ink-strong)">${esc(a)}</span><span class="pill ok">${esc(t('on'))}</span></div>`).join('')
        : `<div class="insp-note">${esc(t('noActive'))}</div>`}
      <div class="insp-btns">
        ${active.length ? btnHtml(t('clearAllN', active.length), 'data-act="turn_off_all"', 'sm') : ''}
        ${btnHtml(t('unload'), 'data-act="unload"', 'sm danger')}
      </div>`;
  } else if (ui.tab === 'inventory') {
    const inv = ui.inv;
    title = ui.cat.inventory === 'chips' ? t('inspChipCrafter') : ui.cat.inventory === 'pods' ? t('inspPods') : t('inspCharKits');
    if (inv && inv.ready) {
      body = `
        <div class="kv"><span>${esc(t('arLv'))}</span><span class="v">${inv.level} / ${inv.maxLevel || 99}</span></div>
        <div class="kv"><span>EXP</span><span class="v">${esc(fmtNum(inv.exp))}</span></div>
        <div class="kv"><span>${esc(t('inspFunds'))}</span><span class="v">${esc(fmtNum(inv.money))} G</span></div>
        <div class="insp-btns">
          ${btnHtml('Lv 99', 'data-set-lv="99"', 'sm')}
          ${btnHtml('+100k G', 'data-add-money="100000"', 'sm')}
          ${btnHtml(t('arMax') + ' G', 'data-max-money="1"', 'sm')}
        </div>
        <div class="insp-sec">${esc(t('arBulk'))}</div>
        <div class="insp-btns">
          ${btnHtml(t('arBulkMat'), 'data-kit="materials"', 'sm')}
          ${btnHtml(t('arBulkRec'), 'data-kit="consumables"', 'sm')}
          ${btnHtml(t('arBulkChips'), 'data-kit="chips"', 'sm')}
        </div>`;
    } else {
      body = `<div class="insp-note">${esc(t('arNoSave'))}</div>
        <div class="insp-btns">${btnHtml(t('arGoSaves'), 'data-goto="saves"', 'sm')}</div>`;
    }
  } else if (ui.tab === 'teleports') {
    title = t('inspNavigation');
    const p = s.pos || { x: 0, y: 0, z: 0 };
    const sl = s.tpSlots || [{ valid: false }, { valid: false }];
    body = `
      <div class="insp-sec">${esc(t('tpLivePos'))}</div>
      <div class="kv"><span>X</span><span class="v">${s.hasPos ? p.x.toFixed(2) : '—'}</span></div>
      <div class="kv"><span>${esc(t('tpYHeight'))}</span><span class="v">${s.hasPos ? p.y.toFixed(2) : '—'}</span></div>
      <div class="kv"><span>Z</span><span class="v">${s.hasPos ? p.z.toFixed(2) : '—'}</span></div>
      <div class="insp-btns">${btnHtml(t('tpCopyXyz'), 'data-act="copy_xyz"', 'sm')}</div>
      <div class="insp-sec">${esc(t('tpQuickSlots'))}</div>
      <div class="insp-btns">
        ${btnHtml(t('tpSaveP1'), 'data-tp-save="0"', 'sm')}
        ${btnHtml(t('tpGoP1'), `data-tp-go="0" ${sl[0]?.valid ? '' : 'disabled'}`, 'sm')}
      </div>
      <div class="insp-btns">
        ${btnHtml(t('tpSaveP2'), 'data-tp-save="1"', 'sm')}
        ${btnHtml(t('tpGoP2'), `data-tp-go="1" ${sl[1]?.valid ? '' : 'disabled'}`, 'sm')}
      </div>`;
  } else if (ui.tab === 'saves') {
    title = t('inspBackups');
    const bks = s.backups || [];
    body = `
      <div class="kv"><span>${esc(t('svBackups'))}</span><span class="v">${bks.length} / 20</span></div>
      <div class="kv"><span>${esc(t('svSavedLabel'))}</span><span class="v">${esc(bks[0]?.when || '—')}</span></div>
      <div class="insp-btns">
        ${btnHtml(t('svBackupNow'), 'data-act="backup_now"', 'sm')}
        ${btnHtml(t('svOpenFolder'), 'data-act="open_saves_dir"', 'sm')}
      </div>
      <div class="insp-note">${esc(t('svNote'))}</div>`;
  } else {
    title = t('inspSystem');
    const upd = s.update || {};
    const fullSha = upd.buildCommit || 'unknown';
    const shortSha = fullSha.length > 12 ? fullSha.slice(0, 12) : fullSha;
    body = `
      <div class="kv"><span>${esc(t('setVersion'))}</span><span class="v">${esc(upd.version || '1.0.0')}</span></div>
      <div class="kv"><span>${esc(t('setBuildCommit'))}</span><span class="v click" data-copy="${esc(fullSha)}" data-copy-msg="setCommitCopied" data-tip="${esc(fullSha)}">${esc(shortSha)}</span></div>
      <div class="kv"><span>${esc(t('setProcess'))}</span><span class="v">${esc(s.attached ? `PID ${s.pid}` : 'Standby')}</span></div>
      ${s.attached ? `<div class="kv"><span>${esc(t('setBase'))}</span><span class="v">${esc(s.base || '—')}</span></div>` : ''}
      <div class="insp-btns">
        ${btnHtml(t('setCheck'), 'data-act="upd_check"', 'sm')}
        ${btnHtml(t('setCopyReport'), 'data-act="diag_copy"', 'sm')}
      </div>
      <div class="insp-note">${esc(t('setInsertHint'))}</div>`;
  }

  const cls = ui.inspReveal ? 'card insp-reveal' : 'card';
  ui.inspReveal = false;
  $('#inspector').innerHTML = `<div class="${cls}"><header><span class="sq"></span><span>${esc(title)}</span></header><div class="body">${body}</div></div>`;
}

// ── Modals & Command Palette ──────────────────────────────────────────────────
function closeModal() {
  const scrim = $('#modal-root .scrim');
  if (!scrim) { ui.modal = null; return; }
  ui.modal = null;
  scrim.classList.add('out');
  setTimeout(() => { if (!ui.modal) $('#modal-root').innerHTML = ''; }, 145);
}

function openRiskModal({ bodyText, onConfirm }) {
  ui.modal = { type: 'risk', onConfirm, backedUp: false };
  $('#modal-root').innerHTML = `<div class="scrim center">
    <div class="modal risk">
      <header>${icons.warn()}<span>${esc(t('riskHeader'))}</span></header>
      <div class="mbody"><p style="font-weight:600;margin-bottom:8px">${esc(t('riskTitle'))}</p><p>${esc(bodyText)}</p></div>
      <div class="mfoot">
        ${btnHtml(t('riskBackup'), 'data-modal="backup"', 'sm')}
        <span style="flex:1"></span>
        ${btnHtml(t('riskCancel'), 'data-modal="cancel"', 'sm')}
        ${btnHtml(t('riskConfirm'), 'data-modal="confirm"', 'sm cta-alert')}
      </div>
    </div>
  </div>`;
}

function openUpdateModal() {
  ui.modal = { type: 'update' };
  const latest = ui.snap?.update?.latest || '';
  $('#modal-root').innerHTML = `<div class="scrim center">
    <div class="modal">
      <header><span class="sq"></span><span>${esc(t('updHeader'))}</span></header>
      <div class="mbody"><p style="font-weight:600;margin-bottom:8px">${esc(t('updTitle'))}${latest ? ` (${esc(latest)})` : ''}</p><p>${esc(t('updText'))}</p></div>
      <div class="mfoot">
        ${btnHtml(t('updLater'), 'data-modal="cancel"', 'sm')}
        ${btnHtml(t('updNow'), 'data-modal="upd_now"', 'sm')}
      </div>
    </div>
  </div>`;
}

function buildPaletteItems() {
  const items = [];
  TABS.forEach((tb) => items.push({ kind: t('palOpen'), label: t(tb.key), run: () => switchTab(tb.id) }));
  items.push({ kind: t('palToggle'), label: t('godmode'), run: () => ipc('controls.godmode') });
  items.push({ kind: t('palToggle'), label: t('oneHit'), run: () => ipc('controls.one_hit_kill') });
  (ui.snap?.patches || []).forEach((p) => {
    if (p.id === 'godmode') return;
    items.push({ kind: t('palToggle'), label: t('p_' + p.id), run: () => ipc('controls.toggle_patch', { id: p.id }) });
  });
  items.push({ kind: t('palAction'), label: t('palTurnOffAll'), run: () => ipc('controls.turn_off_all') });
  items.push({ kind: t('palAction'), label: t('palBackup'), run: () => ipc('saves.backup_now') });
  items.push({ kind: t('palAction'), label: t('palCopyReport'), run: () => ipc('diag.copy') });
  items.push({ kind: t('palAction'), label: t('palCheckUpdates'), run: () => ipc('update.check') });
  items.push({ kind: t('palAction'), label: t('palSwitchLang'), run: () => ipc('settings.update', { lang: getLang() === 'ru' ? 'en' : 'ru' }) });
  const ru = getLang() === 'ru';
  [...(ui.tp?.locations || []), ...(ui.tp?.arenas || [])].forEach((w) => {
    const nm = ru ? w.ru : w.en;
    items.push({ kind: t('palWarp'), label: nm, run: () => ipc('tp.warp', { x: w.pos.x, y: w.pos.y, z: w.pos.z, name: nm }) });
  });
  return items;
}

function renderPaletteList() {
  const list = $('#pal-list');
  if (!list) return;
  const q = ui.palQuery.trim().toLowerCase();
  const all = buildPaletteItems();
  const matches = (q ? all.filter((x) => x.label.toLowerCase().includes(q) || x.kind.toLowerCase().includes(q)) : all).slice(0, 8);
  ui.palMatches = matches;
  if (ui.palSel >= matches.length) ui.palSel = Math.max(0, matches.length - 1);
  list.innerHTML = matches.length
    ? matches.map((m, i) => `<button class="pal-item wipe ${i === ui.palSel ? 'sel' : ''}" data-pal-idx="${i}">
        <span class="kind">${esc(m.kind)}</span><span class="lbl">${esc(m.label)}</span>
      </button>`).join('')
    : `<div class="empty" style="padding:18px 0">${esc(t('palEmpty'))}</div>`;
}

function openPalette() {
  if (ui.modal?.type === 'palette') { closeModal(); return; }
  ui.modal = { type: 'palette' };
  ui.palQuery = '';
  ui.palSel = 0;
  $('#modal-root').innerHTML = `<div class="scrim palette">
    <div class="modal pal">
      <header><span class="sq"></span><span>${esc(t('palHeader'))}</span></header>
      <input class="input" id="pal-input" placeholder="${esc(t('palHint'))}" autocomplete="off">
      <div class="pal-list" id="pal-list"></div>
      <div class="pal-foot">${esc(t('palNav'))}</div>
    </div>
  </div>`;
  renderPaletteList();
  $('#pal-input')?.focus();
}

// ── Event wiring ──────────────────────────────────────────────────────────────
$('#drag').addEventListener('mousedown', (e) => {
  if (e.button === 0) ipc('window.drag').catch(() => {});
});
$('#drag').addEventListener('dblclick', () => {
  ipc('window.toggle_maximize').then((d) => { ui.maximized = !!d?.maximized; renderChrome(); }).catch(() => {});
});
$('#pal-open').addEventListener('click', openPalette);

$('#lang-seg').addEventListener('click', (e) => {
  const b = e.target.closest('button[data-lang]');
  if (!b) return;
  ipc('settings.update', { lang: b.dataset.lang }).catch(() => {});
});

$('#winbtns').addEventListener('click', (e) => {
  const b = e.target.closest('button[data-win]');
  if (!b) return;
  const w = b.dataset.win;
  if (w === 'min') ipc('window.minimize').catch(() => {});
  else if (w === 'max') ipc('window.toggle_maximize').then((d) => { ui.maximized = !!d?.maximized; renderChrome(); }).catch(() => {});
  else if (w === 'close') ipc('window.close').catch(() => {});
});

$('#nav').addEventListener('click', (e) => {
  const b = e.target.closest('.navtab[data-tab]');
  if (b) switchTab(b.dataset.tab);
});

$('#rail').addEventListener('pointerover', (e) => {
  const b = e.target.closest('.cat[data-cat]');
  if (b) { ui.hoverRailCat = b.dataset.cat; syncPointer(b.dataset.cat); }
});
$('#rail').addEventListener('pointerleave', () => {
  ui.hoverRailCat = null;
  syncPointer(ui.cat[ui.tab]);
});
$('#rail').addEventListener('click', (e) => {
  const b = e.target.closest('.cat[data-cat]');
  if (b) switchCat(b.dataset.cat);
});

// Delegated clicks for sheet + inspector + modals
document.addEventListener('click', async (e) => {
  const copyEl = e.target.closest('[data-copy]');
  if (copyEl) {
    flashEl(copyEl);
    await ipc('clipboard.copy', { text: copyEl.dataset.copy }).catch(() => {});
    showToast(t(copyEl.dataset.copyMsg || 'copied'), true);
    return;
  }

  // Modal clicks
  const scrim = e.target.closest('.scrim');
  if (scrim && e.target === scrim) { closeModal(); return; }
  const mBtn = e.target.closest('[data-modal]');
  if (mBtn) {
    const a = mBtn.dataset.modal;
    if (a === 'cancel') closeModal();
    else if (a === 'backup') {
      await ipc('saves.backup_now').catch(() => {});
      mBtn.textContent = t('riskBackedUp');
    } else if (a === 'confirm') {
      const fn = ui.modal?.onConfirm;
      closeModal();
      if (fn) fn();
    } else if (a === 'upd_now') {
      closeModal();
      ipc('update.download').catch(() => {});
    }
    return;
  }
  const palBtn = e.target.closest('[data-pal-idx]');
  if (palBtn) {
    const m = ui.palMatches?.[Number(palBtn.dataset.palIdx)];
    closeModal();
    if (m) m.run();
    return;
  }

  // Segmented controls
  const segBtn = e.target.closest('.seg button');
  if (segBtn) {
    const seg = segBtn.closest('.seg');
    if (seg.dataset.seg === 'damage_mult') {
      ipc('controls.damage_mult', { mult: Number(segBtn.dataset.val) }).catch(() => {});
    } else if (seg.dataset.seg === 'invfilter') {
      ui.invFilter = segBtn.dataset.val; renderSheet();
    } else if (seg.dataset.seg === 'wkind') {
      ui.weaponKind = segBtn.dataset.val; renderSheet();
    } else if (seg.dataset.seg === 'chipsub') {
      ui.chipSub = segBtn.dataset.val; renderSheet();
    } else if (seg.dataset.seg === 'craftlv') {
      ui.craftLv = Number(segBtn.dataset.val); renderSheet();
    } else if (seg.dataset.seg === 'craftmode') {
      ui.craftCustom = segBtn.dataset.val === 'custom'; renderSheet();
    } else if (seg.dataset.seg === 'uiscale') {
      ipc('settings.update', { uiScale: Number(segBtn.dataset.val) }).catch(() => {});
    } else if (seg.dataset.seg === 'lang') {
      ipc('settings.update', { lang: segBtn.dataset.val }).catch(() => {});
    } else if (seg.dataset.wlvId) {
      await ipc('inv.set_weapon_level', { scope: ui.invScope, id: Number(seg.dataset.wlvId), slot: Number(seg.dataset.wlvSlot), level: Number(segBtn.dataset.lv) }).catch(() => {});
      refreshInv();
    } else if (seg.dataset.podLv !== undefined) {
      await ipc('inv.pod_level', { podIndex: Number(seg.dataset.podLv), level: Number(segBtn.dataset.lv) }).catch(() => {});
      refreshInv();
    }
    return;
  }

  // Switches & Patches
  const pBtn = e.target.closest('[data-patch]');
  if (pBtn) { ipc('controls.toggle_patch', { id: pBtn.dataset.patch }).catch(() => {}); return; }
  const setBtn = e.target.closest('[data-set]');
  if (setBtn) {
    const key = setBtn.dataset.set;
    const cur = !!(ui.snap?.settings?.[key]);
    ipc('settings.update', { [key]: !cur }).catch(() => {});
    return;
  }

  // Direct actions
  const actBtn = e.target.closest('[data-act]');
  if (actBtn) {
    flashEl(actBtn);
    const a = actBtn.dataset.act;
    if (a === 'godmode') ipc('controls.godmode').catch(() => {});
    else if (a === 'one_hit_kill') ipc('controls.one_hit_kill').catch(() => {});
    else if (a === 'full_heal') ipc('controls.full_heal').catch(() => {});
    else if (a === 'time_reset') ipc('controls.time_scale', { scale: 1.0 }).catch(() => {});
    else if (a === 'kill_wave') ipc('controls.kill_wave').catch(() => {});
    else if (a === 'auto_trial') ipc('controls.auto_trial').catch(() => {});
    else if (a === 'kill_all') ipc('controls.kill_all').catch(() => {});
    else if (a === 'turn_off_all') ipc('controls.turn_off_all').catch(() => {});
    else if (a === 'unload') ipc('controls.unload').catch(() => {});
    else if (a === 'unlock_all_weapons') { await ipc('inv.unlock_all_weapons', { scope: ui.invScope }).catch(() => {}); refreshInv(); }
    else if (a === 'max_all_weapons') { await ipc('inv.max_all_weapons', { scope: ui.invScope }).catch(() => {}); refreshInv(); }
    else if (a === 'chip_unlock_128') { await ipc('inv.chip_unlock_128', { scope: ui.invScope }).catch(() => {}); refreshInv(); }
    else if (a === 'chip_add_all') { await ipc('inv.chip_add_all', { scope: ui.invScope }).catch(() => {}); refreshInv(); }
    else if (a === 'chip_add') {
      const ct = ui.inv?.chipTypes?.[ui.craftType];
      const doAdd = async () => {
        const w = ui.craftCustom ? Number($('#craft-w-inp')?.value || ui.craftWeight) : ct?.minWeight;
        await ipc('inv.chip_add', { scope: ui.invScope, typeIndex: ui.craftType, level: ct?.hasLevels ? ui.craftLv : 0, weight: w }).catch(() => {});
        refreshInv();
      };
      const hasOs = (ui.inv?.chips || []).some((c) => c.typeId === 0x2A);
      if (ct?.isOs && hasOs) openRiskModal({ bodyText: t('riskChipOs'), onConfirm: doAdd });
      else doAdd();
    }
    else if (a === 'unlock_all_pods') { await ipc('inv.unlock_all_pods', { scope: ui.invScope }).catch(() => {}); refreshInv(); }
    else if (a === 'tp_drawer') { ui.tpDrawer = !ui.tpDrawer; renderSheet(); }
    else if (a === 'tp_use_cur') {
      const p = ui.snap?.pos || { x: 0, y: 0, z: 0 };
      ui.tpForm.x = p.x.toFixed(2); ui.tpForm.y = p.y.toFixed(2); ui.tpForm.z = p.z.toFixed(2);
      renderSheet();
    } else if (a === 'tp_save_wp') {
      const name = ($('#tp-name')?.value || '').trim();
      const x = Number($('#tp-x')?.value), y = Number($('#tp-y')?.value), z = Number($('#tp-z')?.value);
      if (!name) { showToast(t('tpNameRequired'), false); return; }
      if (![x, y, z].every(Number.isFinite)) { showToast(t('tpInvalidCoords'), false); return; }
      await ipc('tp.add_waypoint', { name, x, y, z }).catch(() => {});
      ui.tpForm.name = '';
      refreshTp();
    } else if (a === 'tp_go_xyz') {
      const x = Number($('#tp-x')?.value), y = Number($('#tp-y')?.value), z = Number($('#tp-z')?.value);
      if (![x, y, z].every(Number.isFinite)) { showToast(t('tpInvalidCoords'), false); return; }
      ipc('tp.warp', { x, y, z, name: 'Custom XYZ' }).catch(() => {});
    } else if (a === 'copy_xyz') {
      const p = ui.snap?.pos;
      if (p) { await ipc('clipboard.copy', { text: `${p.x.toFixed(2)}, ${p.y.toFixed(2)}, ${p.z.toFixed(2)}` }).catch(() => {}); showToast(t('tpCopiedXyz')); }
    } else if (a === 'backup_now') ipc('saves.backup_now').catch(() => {});
    else if (a === 'open_saves_dir') ipc('saves.open_folder').catch(() => {});
    else if (a === 'slot_write') { await ipc('saves.write_editor').catch(() => {}); refreshInv(); }
    else if (a === 'slot_discard') { await ipc('saves.discard_editor').catch(() => {}); refreshInv(); }
    else if (a === 'hk_reset') {
      if (ui.confirmKey !== 'hkreset') { setConfirm('hkreset'); renderSheet(); return; }
      ui.confirmKey = null;
      ipc('hotkeys.reset_defaults').catch(() => {});
    }
    else if (a === 'upd_check') ipc('update.check').catch(() => {});
    else if (a === 'upd_download') ipc('update.download').catch(() => {});
    else if (a === 'diag_copy') { await ipc('diag.copy').catch(() => {}); showToast(t('setReportCopied')); }
    return;
  }

  // Other parameterized buttons
  const el = e.target.closest('button');
  if (!el) return;
  if (el.dataset.goto) { switchTab(el.dataset.goto); return; }
  if (el.dataset.kit) { flashEl(el); await ipc('inv.bulk_kit', { scope: ui.invScope, kit: el.dataset.kit }).catch(() => {}); refreshInv(); return; }
  if (el.dataset.giveCat) { flashEl(el); await ipc('inv.give_all_category', { scope: ui.invScope, category: el.dataset.giveCat }).catch(() => {}); refreshInv(); return; }
  if (el.dataset.itemSet) {
    const id = Number(el.dataset.itemSet), qty = Number(el.dataset.qty);
    const run = async () => { await ipc('inv.set_item', { scope: ui.invScope, id, count: qty }).catch(() => {}); refreshInv(); };
    if (el.dataset.risky === '1' && qty > 0) openRiskModal({ bodyText: t('riskItem', el.dataset.name), onConfirm: run });
    else run();
    return;
  }
  if (el.dataset.unlockW) { flashEl(el); await ipc('inv.unlock_weapon', { scope: ui.invScope, id: Number(el.dataset.unlockW) }).catch(() => {}); refreshInv(); return; }
  if (el.dataset.chipMin !== undefined) { flashEl(el); await ipc('inv.chip_set_min', { scope: ui.invScope, slot: Number(el.dataset.chipMin) }).catch(() => {}); refreshInv(); return; }
  if (el.dataset.chipDel !== undefined) {
    const slot = Number(el.dataset.chipDel), eq = el.dataset.equipped === '1';
    const key = `chipdel:${slot}`;
    if (eq && ui.confirmKey !== key) { setConfirm(key); renderSheet(); return; }
    ui.confirmKey = null;
    await ipc('inv.chip_delete', { scope: ui.invScope, slot, force: eq }).catch(() => {});
    refreshInv();
    return;
  }
  if (el.dataset.craftType !== undefined) { ui.craftType = Number(el.dataset.craftType); renderSheet(); return; }
  if (el.dataset.podProg !== undefined) { flashEl(el); await ipc('inv.pod_program_toggle', { scope: ui.invScope, podIndex: Number(el.dataset.podProg) }).catch(() => {}); refreshInv(); return; }
  if (el.dataset.setLv) { flashEl(el); await ipc('inv.set_level', { scope: ui.invScope, level: Number(el.dataset.setLv) }).catch(() => {}); refreshInv(); return; }
  if (el.dataset.addMoney) { flashEl(el); await ipc('inv.set_money', { scope: ui.invScope, add: Number(el.dataset.addMoney) }).catch(() => {}); refreshInv(); return; }
  if (el.dataset.maxMoney) { flashEl(el); await ipc('inv.set_money', { scope: ui.invScope, max: true }).catch(() => {}); refreshInv(); return; }
  if (el.dataset.warpArena !== undefined) {
    const w = ui.tp?.arenas?.[Number(el.dataset.warpArena)];
    if (w) ipc('tp.warp', { x: w.pos.x, y: w.pos.y, z: w.pos.z, name: getLang() === 'ru' ? w.ru : w.en }).catch(() => {});
    return;
  }
  if (el.dataset.warpX !== undefined) {
    flashEl(el);
    ipc('tp.warp', { x: Number(el.dataset.warpX), y: Number(el.dataset.warpY), z: Number(el.dataset.warpZ), name: el.dataset.warpName }).catch(() => {});
    return;
  }
  if (el.dataset.wpDel !== undefined) {
    const idx = Number(el.dataset.wpDel), key = `wpdel:${idx}`;
    if (ui.confirmKey !== key) { setConfirm(key); renderSheet(); return; }
    ui.confirmKey = null;
    await ipc('tp.delete_waypoint', { index: idx }).catch(() => {});
    refreshTp();
    return;
  }
  if (el.dataset.tpSave !== undefined) { ipc('tp.save_slot', { slot: Number(el.dataset.tpSave) }).catch(() => {}); return; }
  if (el.dataset.tpGo !== undefined) { ipc('tp.go_slot', { slot: Number(el.dataset.tpGo) }).catch(() => {}); return; }
  if (el.dataset.editSlot !== undefined) {
    const res = await ipc('saves.open_editor', { slot: Number(el.dataset.editSlot) }).catch(() => null);
    if (res?.slotEditor && ui.snap) ui.snap.slotEditor = res.slotEditor;
    switchTab('inventory');
    refreshInv('slot');
    return;
  }
  if (el.dataset.bkRestore) {
    const id = el.dataset.bkRestore, key = `bkrest:${id}`;
    if (ui.confirmKey !== key) { setConfirm(key); renderSheet(); return; }
    ui.confirmKey = null;
    ipc('saves.restore_backup', { id }).catch(() => {});
    return;
  }
  if (el.dataset.bkDel) {
    const id = el.dataset.bkDel, key = `bkdel:${id}`;
    if (ui.confirmKey !== key) { setConfirm(key); renderSheet(); return; }
    ui.confirmKey = null;
    ipc('saves.delete_backup', { id }).catch(() => {});
    return;
  }
  if (el.dataset.hkCap) { ipc('hotkeys.start_capture', { action: el.dataset.hkCap }).catch(() => {}); return; }
  if (el.dataset.hkClear) { ipc('hotkeys.clear', { action: el.dataset.hkClear }).catch(() => {}); return; }
});

// Input handlers
document.addEventListener('input', (e) => {
  const inp = e.target;
  if (inp.id === 'pal-input') { ui.palQuery = inp.value; ui.palSel = 0; renderPaletteList(); return; }
  if (inp.id === 'slot-name-inp') { ipc('saves.set_name', { name: inp.value }).catch(() => {}); return; }
  if (inp.id === 'tp-name') { ui.tpForm.name = inp.value; return; }
  if (inp.id === 'tp-x') { ui.tpForm.x = inp.value; return; }
  if (inp.id === 'tp-y') { ui.tpForm.y = inp.value; return; }
  if (inp.id === 'tp-z') { ui.tpForm.z = inp.value; return; }
  if (inp.id === 'craft-w-inp') { ui.craftWeight = Number(inp.value) || 4; return; }
  if (inp.dataset.search) {
    ui.search[inp.dataset.search] = inp.value;
    const pos = inp.selectionStart;
    renderSheet();
    const next = $(`input[data-search="${inp.dataset.search}"]`);
    if (next) { next.focus(); next.setSelectionRange(pos, pos); }
  }
});

// Tactile slider dragging
document.addEventListener('pointerdown', (e) => {
  const sl = e.target.closest('.slider[data-slider]');
  if (!sl) return;
  ui.draggingSlider = true;
  sl.classList.add('drag');
  sl.setPointerCapture(e.pointerId);
  const id = sl.dataset.slider;
  const min = Number(sl.dataset.min), max = Number(sl.dataset.max), step = Number(sl.dataset.step);

  const update = (ev, commit) => {
    const r = sl.getBoundingClientRect();
    const pct = Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width));
    const raw = min + pct * (max - min);
    const val = Math.round(raw / step) * step;
    const clamped = Math.max(min, Math.min(max, Number(val.toFixed(3))));
    const p100 = ((clamped - min) / (max - min)) * 100;
    sl.querySelector('.fill').style.width = `${p100}%`;
    sl.querySelector('.thumb').style.left = `${p100}%`;
    const lbl = $(`[data-slider-val="${id}"]`);
    if (lbl) lbl.textContent = id === 'fly_speed' ? `${Math.round(clamped)} m/s` : `${clamped.toFixed(2)}×`;
    if (commit) {
      if (id === 'fly_speed') ipc('controls.free_fly_speed', { speed: clamped }).catch(() => {});
      else if (id === 'time_scale') ipc('controls.time_scale', { scale: clamped }).catch(() => {});
    }
  };
  update(e, false);
  const onMove = (ev) => update(ev, false);
  const onUp = (ev) => {
    sl.classList.remove('drag');
    ui.draggingSlider = false;
    update(ev, true);
    sl.removeEventListener('pointermove', onMove);
    sl.removeEventListener('pointerup', onUp);
  };
  sl.addEventListener('pointermove', onMove);
  sl.addEventListener('pointerup', onUp);
});

// Disable WebView2 browser context menu and built-in reload/devtools/zoom shortcuts
document.addEventListener('contextmenu', (e) => e.preventDefault());

// Keyboard shortcuts
document.addEventListener('keydown', (e) => {
  const k = e.key.toLowerCase();
  if (
    e.key === 'F5' || e.key === 'F12' ||
    (e.ctrlKey && (k === 'r' || k === 'p' || k === 'u' || k === 's' || k === '+' || k === '-' || k === '=' || k === '0')) ||
    (e.ctrlKey && e.shiftKey && (k === 'i' || k === 'j' || k === 'c')) ||
    (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight'))
  ) {
    e.preventDefault();
    return;
  }
  if (e.ctrlKey && (e.key === 'k' || e.key === 'K')) {
    e.preventDefault();
    openPalette();
    return;
  }
  if (ui.modal?.type === 'palette') {
    if (e.key === 'Escape') { e.preventDefault(); closeModal(); return; }
    if (e.key === 'ArrowDown') { e.preventDefault(); ui.palSel = Math.min((ui.palMatches?.length || 1) - 1, ui.palSel + 1); renderPaletteList(); return; }
    if (e.key === 'ArrowUp') { e.preventDefault(); ui.palSel = Math.max(0, ui.palSel - 1); renderPaletteList(); return; }
    if (e.key === 'Enter') {
      e.preventDefault();
      const m = ui.palMatches?.[ui.palSel];
      closeModal();
      if (m) m.run();
      return;
    }
    return;
  }
  if (e.key === 'Escape') {
    if (ui.modal) { closeModal(); return; }
    if (ui.snap?.capturingHotkey) { ipc('hotkeys.cancel_capture').catch(() => {}); return; }
  }
  if (e.target.tagName === 'INPUT') return;
  if (e.ctrlKey && e.key >= '1' && e.key <= '5') {
    e.preventDefault();
    switchTab(TABS[Number(e.key) - 1].id);
  }
});

window.addEventListener('resize', () => {
  syncNavAnchor();
  syncPointer(ui.hoverRailCat || ui.cat[ui.tab]);
  document.querySelectorAll('.seg').forEach((seg) => syncSegThumb(seg, true));
});

// ── Boot ──────────────────────────────────────────────────────────────────────
function setupResizeEdges() {
  const box = $('#edges');
  box.innerHTML = ['n', 's', 'e', 'w', 'nw', 'ne', 'sw', 'se']
    .map((d) => `<div class="edge ${d}" data-edge="${d}"></div>`).join('');
  box.addEventListener('mousedown', (e) => {
    const el = e.target.closest('[data-edge]');
    if (el && e.button === 0) ipc('window.resize', { dir: el.dataset.edge }).catch(() => {});
  });
}

async function init() {
  setupResizeEdges();
  renderChrome();
  renderNav();
  renderRail();
  renderSheet();
  renderInspector();
  renderHintbar();
  try {
    const snap = await ipc('state.snapshot');
    if (snap?.settings?.tab && TABS.some((x) => x.id === snap.settings.tab)) {
      ui.tab = snap.settings.tab;
    }
    window.__nierPushState(snap);
    renderNav();
    renderRail();
    renderSheet();
    renderInspector();
  } catch (_) {}
  refreshTp();
  try {
    await Promise.race([document.fonts.ready, new Promise((r) => setTimeout(r, 250))]);
  } catch (_) {}
  requestAnimationFrame(() => requestAnimationFrame(() => {
    syncNavAnchor();
    syncPointer(ui.cat[ui.tab]);
    document.querySelectorAll('.seg').forEach((seg) => syncSegThumb(seg, true));
    ipc('window.ready').catch(() => {});
  }));
}

window.__nierDebug = {
  switchTab,
  switchCat,
  openPalette,
  closeModal,
  openRisk: () => openRiskModal({ bodyText: t('riskChipOs'), onConfirm: () => {} }),
  setLang: (l) => ipc('settings.update', { lang: l }),
  getState: () => ui,
};

init();
