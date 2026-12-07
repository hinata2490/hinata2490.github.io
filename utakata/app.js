// うたかた：文字と地図で世界を歩く画面。
// 世界の事実はすべて kernel.wasm（worker.js 経由）から受け取る。この画面は事実を作らない。
'use strict';

const SAVE_KEY = 'utakata.save.v1';
const $ = (sel) => document.querySelector(sel);

// ───────── 小道具 ─────────

function h(tag, attrs, ...kids) {
  const el = document.createElement(tag);
  if (attrs) {
    for (const [k, v] of Object.entries(attrs)) {
      if (v === null || v === undefined || v === false) continue;
      if (k === 'class') el.className = v;
      else if (k === 'text') el.textContent = v;
      else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
      else el.setAttribute(k, v === true ? '' : v);
    }
  }
  for (const kid of kids.flat()) {
    if (kid === null || kid === undefined || kid === false) continue;
    el.append(kid);
  }
  return el;
}

const SVG_NS = 'http://www.w3.org/2000/svg';
function s(tag, attrs, ...kids) {
  const el = document.createElementNS(SVG_NS, tag);
  if (attrs) for (const [k, v] of Object.entries(attrs)) if (v !== null && v !== undefined) el.setAttribute(k, v);
  for (const kid of kids.flat()) if (kid) el.append(kid);
  return el;
}

/** 数を漢数字に（三十三、百五十）。 */
function kan(n) {
  n = Math.floor(Math.abs(n));
  if (n === 0) return '〇';
  const d = '〇一二三四五六七八九';
  let out = '';
  if (n >= 10000) { out += kan(Math.floor(n / 10000)) + '万'; n %= 10000; }
  for (const [c, v] of [['千', 1000], ['百', 100], ['十', 10]]) {
    const q = Math.floor(n / v);
    if (q) { out += (q > 1 ? d[q] : '') + c; n %= v; }
  }
  if (n) out += d[n];
  return out;
}
/** 年号の書き方（四五一）。カーネルの表記に合わせる。 */
const yearKan = (n) => String(n).split('').map((c) => '〇一二三四五六七八九'[+c]).join('');

function span(days) {
  if (days % 360 === 0) return `${kan(days / 360)}年`;
  if (days === 30) return 'ひと月';
  if (days % 30 === 0) return `${kan(days / 30)}か月`;
  return `${kan(days)}日`;
}

const KIND_CLASS = {};
for (const [cls, kinds] of Object.entries({
  dusk: 'died funeral mourning mourning_others widowed failing bedridden began_to_fail took_to_bed household_dissolved',
  ill: 'ill ill_others fell_ill',
  bud: 'born newborn with_child with_child_others conceived birth_due recovered came_of_age coming_of_age',
  knot: 'betrothed married wedding',
  storm: 'shortage stores_low hard_winter weather drought flood blight frost hail fire long_rain shortage_began no_trade wedding_called_off',
})) for (const k of kinds.split(' ')) KIND_CLASS[k] = `k-${cls}`;

/** 名前を「その人の記録」への入口にする。 */
function who(id, text, gone) {
  return h('span', { class: gone ? 'who gone' : 'who', 'data-person': id, tabindex: '0', role: 'link', text });
}

/** カーネルの文の中に出てくる人の名を、その人への入口にする。 */
function linked(text, people) {
  const frag = document.createDocumentFragment();
  const marks = [];
  const list = (people || [])
    .map((p) => ({ id: p.id, key: p.name.split('・')[0] }))
    .sort((a, b) => b.key.length - a.key.length);
  for (const p of list) {
    let from = 0;
    for (;;) {
      const i = text.indexOf(p.key, from);
      if (i < 0) break;
      const j = i + p.key.length;
      if (!marks.some((m) => i < m.j && j > m.i)) { marks.push({ i, j, id: p.id }); break; }
      from = i + 1;
    }
  }
  marks.sort((a, b) => a.i - b.i);
  let at = 0;
  for (const m of marks) {
    frag.append(text.slice(at, m.i), who(m.id, text.slice(m.i, m.j)));
    at = m.j;
  }
  frag.append(text.slice(at));
  return frag;
}

function block(title, ...kids) {
  return h('section', { class: 'block' }, h('h2', { text: title }), ...kids);
}
function itemList(items, render) {
  return h('ul', { class: 'items' }, items.map((it) => h('li', { class: KIND_CLASS[it.kind] || null }, render(it))));
}

// ───────── カーネルとの往復 ─────────

const worker = new Worker('worker.js');
let seq = 0;
const pending = new Map();
worker.onmessage = (e) => {
  const { id, res, error } = e.data;
  const p = pending.get(id);
  pending.delete(id);
  if (error) p.reject(new Error(error)); else p.resolve(res);
};
worker.onerror = (e) => {
  for (const p of pending.values()) p.reject(new Error(e.message || 'worker error'));
  pending.clear();
};
function ask(req) {
  return new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, { resolve, reject });
    worker.postMessage({ id, req });
  }).then((r) => {
    if (!r.ok) throw new Error(r.error);
    return r;
  });
}

// ───────── 状態 ─────────

const S = {
  seed: null,
  actions: [],      // [['w', 日数] | ['t', 行き先]]：この並びを再生すれば同じ世界に戻る
  notebook: {},     // 心に留めた人。最後に会ったときの姿だけを覚えている
  sum: null, map: null, scene: null,
  view: 'today',
  pick: null,       // 地図で選んだ行き先
  passed: null,     // 直前に過ごした日々の知らせ
  road: null,       // 直前の道中
  reunions: {},     // この滞在で再会した人の、以前の姿
  busy: false,
  canSave: true,
  trail: [],        // 人の記録をたどった履歴
  omni: false,
};

function readSave() {
  try { return JSON.parse(localStorage.getItem(SAVE_KEY)); } catch (e) { return null; }
}
function writeSave() {
  try {
    localStorage.setItem(SAVE_KEY, JSON.stringify({
      v: 1, seed: S.seed, actions: S.actions, day: S.sum ? S.sum.day : null, notebook: S.notebook,
    }));
    S.canSave = true;
  } catch (e) { S.canSave = false; }
}
function record(action) {
  const last = S.actions[S.actions.length - 1];
  if (action[0] === 'w' && last && last[0] === 'w') last[1] += action[1];
  else S.actions.push(action);
  writeSave();
}

const here = () => S.sum.player.settlement;
const spot = (id) => S.map.settlements.find((x) => x.id === id);

// ───────── はじまり ─────────

function veil(kicker, ...body) {
  $('#veil').hidden = false;
  $('.veil-kicker').textContent = kicker;
  $('#veil-body').replaceChildren(...body);
}
function unveil() { $('#veil').hidden = true; }

function showStart() {
  const seed = h('input', { id: 'seed', type: 'number', min: '1', placeholder: 'おまかせ', inputmode: 'numeric' });
  const go = h('button', { type: 'button', class: 'primary', id: 'begin', text: '目を覚ます' });
  go.addEventListener('click', () => {
    const typed = seed.value.trim();
    const n = /^\d+$/.test(typed) && typed !== '0' ? typed : String(1 + (crypto.getRandomValues(new Uint32Array(1))[0] % 2000000000));
    begin(n);
  });
  veil('灯暦四五一年、春',
    h('p', { class: 'lead', text: 'あなたは、人よりずっと長く生きる魔法使い。' }),
    h('p', { text: 'この世界の人々は、あなたがいてもいなくても、生まれ、働き、想い合い、老いて、土に還っていく。' }),
    h('p', { text: 'いまのあなたにできるのは、歩くこと、留まること、見ていること。' }),
    h('p', { class: 'small', text: '言葉を交わすこと、魔法、国と戦は、このあとの段階で加わります。世界の番号が同じなら、同じ世界が生まれます。' }),
    h('div', { class: 'row' }, h('label', { for: 'seed', text: '世界の番号' }), seed, go));
}

async function begin(seed) {
  veil('灯暦三〇一年から', h('p', { class: 'lead pulse', text: '百五十年ぶんの暮らしを紡いでいます……' }));
  try {
    S.sum = await ask({ cmd: 'new', seed });
    S.seed = seed; S.actions = []; S.notebook = {}; S.reunions = {}; S.passed = null; S.road = null; S.pick = null;
    writeSave();
    await refresh();
    unveil();
  } catch (e) { fail(e); }
}

async function resume(save) {
  const line = h('p', { class: 'lead pulse', text: '世界を思い出しています……' });
  veil('つづきから', line);
  try {
    S.sum = await ask({ cmd: 'new', seed: save.seed });
    S.seed = save.seed; S.notebook = save.notebook || {};
    for (const [kind, value] of save.actions || []) {
      if (kind === 'w') {
        let left = value;
        while (left > 0) {
          const n = Math.min(left, 1800);
          const r = await ask({ cmd: 'wait', days: n });
          left -= n;
          line.textContent = `世界を思い出しています……　${r.date}`;
        }
      } else {
        await ask({ cmd: 'travel', to: value });
      }
    }
    S.actions = save.actions || [];
    await refresh();
    unveil();
  } catch (e) {
    veil('つづきを読み込めませんでした',
      h('p', { text: '前に遊んだ世界を再現できませんでした。ゲームの中身が更新されたためかもしれません。' }),
      h('p', { class: 'small', text: String(e.message || e) }),
      h('div', { class: 'row' }, h('button', { type: 'button', class: 'primary', id: 'restart', text: '新しい世界を始める', onclick: showStart })));
  }
}

function fail(e) {
  veil('止まってしまいました',
    h('p', { text: '世界を動かしている部分で問題が起きました。ページを読み込み直すと、つづきから再開します。' }),
    h('p', { class: 'small', text: String((e && e.message) || e) }));
}

// ───────── 世界を読み直す ─────────

async function refresh() {
  S.sum = await ask({ cmd: 'summary' });
  [S.map, S.scene] = await Promise.all([ask({ cmd: 'map' }), ask({ cmd: 'scene' })]);
  await meetAgain();
  writeSave();
  renderAll();
}

function snapshot(p) {
  return {
    id: p.id, name: p.name, label: p.label, age: p.age, alive: p.alive,
    day: S.sum.day, year: S.sum.year, place: p.home ? p.home.id : null, placeName: p.home ? p.home.name : null,
    died: p.died ? { date: p.died.date, age: p.died.age } : null,
    left: p.left ? p.left.date : null, moved: null,
  };
}

/** 覚え書きの人のうち、いまいる土地で消息が分かる人だけを更新する。 */
async function meetAgain() {
  for (const id of Object.keys(S.notebook)) {
    const snap = S.notebook[id];
    const p = await ask({ cmd: 'person', id: Number(id) });
    const homeId = p.home ? p.home.id : null;
    if (homeId === here()) {
      if (!S.reunions[id] && S.sum.day - snap.day >= 360) S.reunions[id] = { ...snap };
      S.notebook[id] = snapshot(p);
    } else if (snap.place === here() && p.home) {
      snap.moved = p.home.name;
    }
  }
}

// ───────── 描く ─────────

const SEASON_KEY = { 春: 'spring', 夏: 'summer', 秋: 'autumn', 冬: 'winter' };

function renderAll() {
  document.documentElement.dataset.season = SEASON_KEY[S.sum.season] || 'spring';
  const [year, day] = S.sum.date.split(' ');
  $('#ds-year').textContent = year;
  $('#ds-day').textContent = day;
  $('#ds-season').textContent = S.sum.season;
  const me = spot(here());
  const realm = S.map.realms.find((r) => r.id === me.realm);
  $('#place-realm').textContent = realm ? realm.name : '';
  $('#place-name').textContent = me.name;
  for (const b of document.querySelectorAll('#tabs button')) b.setAttribute('aria-current', String(b.dataset.view === S.view));
  renderMap();
  renderDest();
  renderNotice();
  renderView();
}

function setBusy(on, text) {
  S.busy = on;
  for (const b of document.querySelectorAll('#side button, #side input')) b.disabled = on;
  $('#busy').textContent = on ? (text || '') : '';
}

// ── 地図 ──

const REALM_TINT = ['#7f9c66', '#a08c5f', '#6289a0', '#8d7aa0'];

function glyph(terrain) {
  switch (terrain) {
    case 'mountain': return 'M-34 0 l17 -30 l17 30 M-8 0 l22 -42 l22 42';
    case 'hill': return 'M-36 0 q16 -24 32 0 M-2 0 q16 -24 32 0';
    case 'forest': return 'M-24 0 v-10 m-9 0 l9 -20 l9 20 z M8 0 v-10 m-9 0 l9 -20 l9 20 z';
    case 'coast': return 'M-36 -8 q9 -9 18 0 t18 0 t18 0 t18 0 M-28 6 q9 -9 18 0 t18 0 t18 0';
    case 'river': return 'M-36 0 q12 -14 24 0 t24 0 t24 0';
    default: return 'M-20 0 v-9 M-8 0 v-13 M4 0 v-9 M16 0 v-12';
  }
}

function shortestPath(from, to) {
  const dist = new Map([[from, 0]]);
  const prev = new Map();
  const done = new Set();
  for (;;) {
    let cur = null;
    for (const [id, d] of dist) if (!done.has(id) && (cur === null || d < dist.get(cur))) cur = id;
    if (cur === null) return null;
    if (cur === to) break;
    done.add(cur);
    for (const r of S.map.routes) {
      const next = r.a === cur ? r.b : r.b === cur ? r.a : null;
      if (next === null) continue;
      const d = dist.get(cur) + r.days;
      if (!dist.has(next) || d < dist.get(next)) { dist.set(next, d); prev.set(next, cur); }
    }
  }
  const path = [];
  for (let at = to; at !== from; at = prev.get(at)) path.unshift(at);
  return { path, days: dist.get(to) };
}

/** 地名が重ならない置き場所を、町から順に決める（下・上・右・左の順に試す）。 */
function placeLabels(settlements) {
  const boxes = settlements.map((p) => ({ x0: p.x - 22, x1: p.x + 22, y0: p.y - 22, y1: p.y + 22 }));
  const out = new Map();
  const order = settlements.slice().sort((a, b) => (a.kind === 'town' ? 0 : 1) - (b.kind === 'town' ? 0 : 1) || a.id - b.id);
  for (const p of order) {
    const size = p.kind === 'town' ? 41 : 36;
    const w = p.name.length * size * 1.04, hgt = size * 1.1;
    const tries = [
      { x: p.x, y: p.y + 56, anchor: 'middle', x0: p.x - w / 2, y0: p.y + 56 - hgt },
      { x: p.x, y: p.y - 30, anchor: 'middle', x0: p.x - w / 2, y0: p.y - 30 - hgt },
      { x: p.x + 28, y: p.y + 11, anchor: 'start', x0: p.x + 28, y0: p.y + 11 - hgt },
      { x: p.x - 28, y: p.y + 11, anchor: 'end', x0: p.x - 28 - w, y0: p.y + 11 - hgt },
    ].map((c) => ({ ...c, x1: c.x0 + w, y1: c.y0 + hgt * 1.15 }));
    const cost = (c) => boxes.reduce((sum, b) => {
      const ox = Math.min(c.x1, b.x1) - Math.max(c.x0, b.x0), oy = Math.min(c.y1, b.y1) - Math.max(c.y0, b.y0);
      return sum + (ox > 0 && oy > 0 ? ox * oy : 0);
    }, 0) + (c.x0 < -85 || c.x1 > 1085 || c.y0 < -55 || c.y1 > 1085 ? 1e6 : 0);
    let best = tries[0];
    for (const c of tries) if (cost(c) < cost(best)) best = c;
    boxes.push(best);
    out.set(p.id, { x: best.x, y: best.y, anchor: best.anchor, size });
  }
  return out;
}

function renderMap() {
  const svg = $('#map');
  const kids = [];
  kids.push(s('defs', null, s('filter', { id: 'soft', x: '-50%', y: '-50%', width: '200%', height: '200%' }, s('feGaussianBlur', { stdDeviation: '60' }))));
  const tint = s('g', { filter: 'url(#soft)', opacity: '0.42' });
  for (const p of S.map.settlements) tint.append(s('circle', { cx: p.x, cy: p.y, r: p.kind === 'town' ? 150 : 110, fill: REALM_TINT[p.realm % REALM_TINT.length] }));
  kids.push(tint);

  for (const p of S.map.settlements) {
    const offsets = [[-78, -40], [70, -58], [86, 30]];
    for (let i = 0; i < offsets.length; i++) {
      if ((p.id + i) % 3 === 2) continue;
      kids.push(s('path', { class: 'glyph', d: glyph(p.terrain), transform: `translate(${p.x + offsets[i][0]} ${p.y + offsets[i][1]})` }));
    }
  }

  const chosen = S.pick !== null ? shortestPath(here(), S.pick) : null;
  const chosenEdges = new Set();
  if (chosen) {
    let at = here();
    for (const next of chosen.path) { chosenEdges.add(`${Math.min(at, next)}-${Math.max(at, next)}`); at = next; }
  }
  for (const r of S.map.routes) {
    const a = spot(r.a), b = spot(r.b);
    const near = r.a === here() || r.b === here();
    const isChosen = chosenEdges.has(`${Math.min(r.a, r.b)}-${Math.max(r.a, r.b)}`);
    kids.push(s('line', { class: `road${near ? ' near' : ''}${isChosen ? ' chosen' : ''}`, x1: a.x, y1: a.y, x2: b.x, y2: b.y }));
    if (near || isChosen) {
      const t = s('text', { class: 'days', x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 - 10, 'text-anchor': 'middle' });
      t.textContent = `${kan(r.days)}日`;
      kids.push(t);
    }
  }

  const labels = placeLabels(S.map.settlements);
  for (const p of S.map.settlements) {
    const g = s('g', { class: `spot${p.here ? ' here' : ''}${S.pick === p.id ? ' picked' : ''}`, 'data-spot': p.id, tabindex: '0', role: 'button' });
    const title = s('title'); title.textContent = p.here ? `${p.name}（いまいる所）` : p.name;
    g.append(title);
    if (p.here) g.append(s('circle', { class: 'glow', cx: p.x, cy: p.y, r: 46 }));
    if (p.kind === 'town') g.append(s('rect', { class: 'mark', x: p.x - 16, y: p.y - 16, width: 32, height: 32 }));
    else g.append(s('circle', { class: 'mark', cx: p.x, cy: p.y, r: p.kind === 'village' ? 13 : 8 }));
    if (p.shortage && p.here) g.append(s('circle', { class: 'hungry', cx: p.x, cy: p.y, r: 30 }));
    const at = labels.get(p.id);
    const label = s('text', { x: at.x, y: at.y, 'text-anchor': at.anchor, 'font-size': at.size });
    label.textContent = p.name;
    g.append(label);
    kids.push(g);
  }
  svg.replaceChildren(...kids);
}

function renderDest() {
  const box = $('#dest');
  if (S.pick === null || S.pick === here()) { box.replaceChildren(); return; }
  const target = spot(S.pick);
  const found = shortestPath(here(), S.pick);
  if (!found) {
    box.replaceChildren(h('p', { text: `${target.name}へ通じる道は、いまのところ無い。` }));
    return;
  }
  const via = found.path.slice(0, -1).map((id) => spot(id).name);
  const text = via.length
    ? `${target.name}へ。${via.join('、')}を通って、歩いて${kan(found.days)}日。`
    : `${target.name}へ。歩いて${kan(found.days)}日。`;
  box.replaceChildren(
    h('p', { text }),
    h('div', { class: 'row' },
      h('button', { type: 'button', class: 'primary', id: 'walk-go', text: '歩いて行く', disabled: S.busy, onclick: () => walk(found.path) }),
      h('button', { type: 'button', class: 'quiet', id: 'walk-cancel', text: 'やめる', onclick: () => { S.pick = null; renderMap(); renderDest(); } })));
}

// ── 過ぎた日々・道中 ──

function newsItem(n) {
  const li = h('li', { class: KIND_CLASS[n.kind] || null, text: n.text });
  if (n.actors && n.actors.length) { li.dataset.person = n.actors[0]; li.dataset.open = ''; li.tabIndex = 0; }
  return li;
}

function renderNotice() {
  const box = $('#notice');
  const kids = [];
  if (S.road) {
    kids.push(h('h2', { text: '道中' }), ...S.road.map((t) => h('p', { text: t })));
  }
  if (S.passed) {
    const { days, news, hidden } = S.passed;
    kids.push(h('h2', { text: `${span(days)}が過ぎた。` }));
    if (!news.length) {
      kids.push(h('p', { class: 'soft', text: 'とりたてて耳に入ることはなかった。' }));
    } else if (days <= 360) {
      kids.push(h('ul', { class: 'items' }, news.map(newsItem)));
    } else {
      const byYear = new Map();
      for (const n of news) {
        const y = n.date.split(' ')[0];
        if (!byYear.has(y)) byYear.set(y, []);
        byYear.get(y).push(n);
      }
      const years = [...byYear.keys()].reverse();
      years.forEach((y, i) => {
        const d = h('details', { open: i < 2 },
          h('summary', { text: `${y}（${kan(byYear.get(y).length)}件）` }),
          h('ul', { class: 'items' }, byYear.get(y).map(newsItem)));
        kids.push(d);
      });
    }
    if (hidden) kids.push(h('p', { class: 'small', text: `このほかに、日々の小さな出来事が${kan(hidden)}件あった。` }));
  }
  if (kids.length) {
    kids.push(h('button', { type: 'button', class: 'quiet dismiss', id: 'notice-close', text: '読み終えた', onclick: () => { S.passed = null; S.road = null; renderNotice(); } }));
  }
  box.replaceChildren(...kids);
}

// ── 見るもの ──

let viewToken = 0;
function renderView() {
  const token = ++viewToken;
  const box = $('#view');
  const put = (...kids) => { if (token === viewToken) box.replaceChildren(...kids); };
  const views = { today: viewToday, people: viewPeople, chronicle: viewChronicle, graves: viewGraves, land: viewLand, notebook: viewNotebook, world: viewWorld };
  Promise.resolve(views[S.view](put)).catch((e) => put(h('p', { class: 'small', text: `読み込めませんでした：${e.message}` })));
}

function viewToday(put) {
  const sc = S.scene;
  const kids = [
    h('p', { class: 'lead', text: sc.sky }),
    h('p', { class: 'lead', text: sc.feel }),
  ];
  kids.push(block('今日',
    sc.today.length
      ? itemList(sc.today, (it) => linked(it.text, it.people))
      : h('p', { class: 'soft', text: '今日は、とりたてて記すことのない一日だ。' })));

  const mine = Object.values(S.notebook).filter((n) => n.place === here());
  const movedAway = Object.values(S.notebook).filter((n) => n.place !== here() && n.moved && n.day < S.sum.day);
  if (mine.length || movedAway.length) {
    const lines = [];
    for (const n of mine) {
      const before = S.reunions[n.id];
      const li = h('li', { class: n.alive ? 'k-knot' : 'k-dusk' });
      if (n.alive && !n.left) {
        li.append(who(n.id, n.label), `　${kan(n.age)}歳。`);
        if (before) li.append(`最後に会ったときは${kan(before.age)}歳だった。あれから${kan(Math.floor((n.day - before.day) / 360))}年になる。`);
      } else if (n.left) {
        li.append(who(n.id, n.name, true), `は、${n.left}にこの土地を出て、よそへ行ったという。`);
      } else {
        li.append(who(n.id, n.name, true), `は、${n.died.date}に亡くなっていた。享年${kan(n.died.age)}。`);
        if (before && before.alive) li.append(`最後に会ったときは${kan(before.age)}歳だった。`);
      }
      lines.push(li);
    }
    for (const n of movedAway) {
      lines.push(h('li', null, `${n.name}は、${n.moved}へ移ったと聞いた。`));
    }
    kids.push(block('知っている人', h('ul', { class: 'items' }, lines)));
  }

  if (sc.ongoing.length) kids.push(block('いま続いていること', itemList(sc.ongoing, (it) => linked(it.text, it.people))));
  if (sc.recent.length) kids.push(block('このところ', itemList(sc.recent, (it) => linked(it.text, it.people))));
  if (sc.heard.length) kids.push(block('風の便り', itemList(sc.heard, (it) => linked(it.text, it.people))));
  if (sc.upcoming.length) {
    kids.push(block('これから', itemList(sc.upcoming, (it) => [
      h('span', { class: 'when', text: `${it.in_days === 0 ? '今日' : it.in_days === 1 ? '明日' : `${kan(it.in_days)}日後`}　${it.date}` }),
      linked(it.text, it.people),
    ])));
  }
  if (sc.people.length) {
    kids.push(block('見かけた人', h('ul', { class: 'items' }, sc.people.map((p) =>
      h('li', null, who(p.id, p.label), `（${kan(p.age)}）　${p.line}`)))));
  }
  kids.push(h('section', { class: 'block' }, h('p', { class: 'soft', text: sc.year_line })));
  put(...kids);
}

const peopleState = { sort: 'age', filter: '' };
async function viewPeople(put) {
  const r = await ask({ cmd: 'people', limit: 2000, sort: peopleState.sort });
  const body = h('tbody');
  const fill = () => {
    const f = peopleState.filter.trim();
    const rows = f ? r.rows.filter((p) => p.name.includes(f) || p.occupation_name.includes(f)) : r.rows;
    body.replaceChildren(...rows.map((p) => h('tr', { 'data-person': p.id, 'data-open': '', tabindex: '0' },
      h('td', { text: p.name }),
      h('td', { class: 'num', text: String(p.age) }),
      h('td', { text: p.occupation_name }),
      h('td', { class: 'small', text: p.head ? '家の主' : '' }))));
  };
  fill();
  const sortButton = (key, label) => h('button', {
    type: 'button', id: `sort-${key}`, 'aria-pressed': String(peopleState.sort === key), text: label,
    onclick: () => { peopleState.sort = key; renderView(); },
  });
  const filter = h('input', { id: 'people-filter', type: 'search', placeholder: '名前や仕事でさがす', value: peopleState.filter });
  filter.addEventListener('input', () => { peopleState.filter = filter.value; fill(); });
  put(
    h('p', { class: 'lead', text: `${r.name}には、いま${kan(r.total)}人が暮らしている。` }),
    h('section', { class: 'block' },
      h('div', { class: 'toolbar' }, filter, h('span', { text: '並べ方' }),
        sortButton('age', '年の順'), sortButton('name', '名前'), sortButton('occupation', '仕事'), sortButton('household', '家ごと')),
      h('div', { class: 'tablewrap' }, h('table', { class: 'list' },
        h('thead', null, h('tr', null, h('th', { text: '名' }), h('th', { class: 'num', text: '歳' }), h('th', { text: '仕事' }), h('th', { text: '' }))),
        body))));
}

const chronState = { sig: 2, shown: 100 };
async function viewChronicle(put) {
  const r = await ask({ cmd: 'chronicle', settlement: here(), min_sig: chronState.sig, limit: 1000 });
  const events = r.events.slice().reverse();
  const list = h('ul', { class: 'items' });
  const more = h('button', { type: 'button', id: 'chron-more', text: 'さらに古い記録', onclick: () => { chronState.shown += 200; fill(); } });
  const fill = () => {
    list.replaceChildren(...events.slice(0, chronState.shown).map((e) => {
      const li = h('li', { class: KIND_CLASS[e.kind] || null }, h('span', { class: 'when', text: e.date }), e.text);
      if (e.actors.length) { li.dataset.person = e.actors[0]; li.dataset.open = ''; li.tabIndex = 0; }
      return li;
    }));
    more.hidden = chronState.shown >= events.length;
  };
  fill();
  const select = h('select', { id: 'chron-sig' },
    h('option', { value: '3', text: '大きな出来事だけ' }),
    h('option', { value: '2', text: '主な出来事' }),
    h('option', { value: '1', text: '細かなことも' }));
  select.value = String(chronState.sig);
  select.addEventListener('change', () => { chronState.sig = Number(select.value); chronState.shown = 100; renderView(); });
  put(
    h('p', { class: 'lead', text: `${S.scene.name}の年代記。新しい出来事から順に並んでいる。` }),
    h('section', { class: 'block' },
      h('div', { class: 'toolbar' }, h('label', { for: 'chron-sig', text: '載せる出来事' }), select,
        h('span', { class: 'small', text: `記録は${kan(r.total)}件` })),
      list, h('div', { class: 'row', style: 'margin-top:14px' }, more)));
}

async function viewGraves(put) {
  let offset = 0;
  const list = h('div');
  const more = h('button', { type: 'button', id: 'graves-more', text: 'さらに古い墓' });
  const head = h('p', { class: 'lead' });
  const load = async () => {
    const r = await ask({ cmd: 'graveyard', offset, limit: 50 });
    head.textContent = `${r.name}の墓地には、${kan(r.total)}の墓がある。`;
    for (const g of r.graves) {
      list.append(h('div', { class: 'grave' },
        h('div', null, who(g.id, g.name, true), h('span', { class: 'years', text: `${g.years}　享年${kan(g.age)}` })),
        h('p', { text: g.epitaph || '' })));
    }
    offset += r.graves.length;
    more.hidden = offset >= r.total;
  };
  more.addEventListener('click', load);
  await load();
  put(head, h('section', { class: 'block' }, list, h('div', { class: 'row', style: 'margin-top:14px' }, more)));
}

function popChart(history) {
  const W = 640, H = 150, L = 46, R = 12, T = 12, B = 24;
  const pops = history.map((x) => x.pop);
  const lo = Math.min(...pops), hi = Math.max(...pops);
  const pad = Math.max(5, Math.round((hi - lo) * 0.15));
  const y0 = lo - pad, y1 = hi + pad;
  const x = (i) => L + (i * (W - L - R)) / Math.max(1, history.length - 1);
  const y = (v) => T + ((y1 - v) * (H - T - B)) / (y1 - y0);
  const line = history.map((p, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(p.pop).toFixed(1)}`).join(' ');
  const area = `${line} L${x(history.length - 1)} ${H - B} L${x(0)} ${H - B} Z`;
  const label = (tx, ty, text, anchor) => { const t = s('text', { x: tx, y: ty, 'text-anchor': anchor }); t.textContent = text; return t; };
  const last = history.length - 1;
  return s('svg', { class: 'chart', viewBox: `0 0 ${W} ${H}`, role: 'img', 'aria-label': '人の数の移り変わり' },
    s('line', { x1: L, y1: y(hi), x2: W - R, y2: y(hi), stroke: 'var(--line)' }),
    s('line', { x1: L, y1: y(lo), x2: W - R, y2: y(lo), stroke: 'var(--line)' }),
    s('path', { d: area, fill: 'var(--season)', opacity: '0.14' }),
    s('path', { d: line, fill: 'none', stroke: 'var(--season)', 'stroke-width': '2' }),
    s('circle', { cx: x(last), cy: y(pops[last]), r: 4, fill: 'var(--lamp)' }),
    label(L - 6, y(hi) + 4, String(hi), 'end'),
    hi !== lo ? label(L - 6, y(lo) + 4, String(lo), 'end') : null,
    label(L, H - 6, `${history[0].year}年`, 'start'),
    label(W - R, H - 6, `${history[last].year}年`, 'end'));
}

async function viewLand(put) {
  const st = await ask({ cmd: 'settlement', id: here(), history_years: 60 });
  const kindName = { town: '町', village: '村', hamlet: '里' }[st.kind] || '';
  const fact = (k, v) => h('div', null, h('dt', { text: k }), h('dd', { text: /^〇/.test(v) ? 'まだない' : v }));
  const kids = [
    h('p', { class: 'lead', text: `${st.long_name}。${st.realm.name}の${kindName}で、灯暦${yearKan(st.founded_year)}年からの記録がある。` }),
    h('p', { class: 'lead', text: `${st.food.text}${st.weather.text}` }),
    block('暮らし', h('dl', { class: 'facts' },
      fact('人の数', `${kan(st.population)}人`), fact('家', `${kan(st.households)}軒`),
      fact('子ども', `${kan(st.age_bands.children + st.age_bands.youths)}人`), fact('大人', `${kan(st.age_bands.adults)}人`),
      fact('年寄り', `${kan(st.age_bands.elders)}人`), fact('畑', `${kan(st.plots)}枚`),
      fact('今年生まれた子', `${kan(st.year_to_date.births)}人`), fact('今年の弔い', `${kan(st.year_to_date.deaths)}件`),
      fact('今年の祝言', `${kan(st.year_to_date.marriages)}組`), fact('墓', `${kan(st.graves)}基`))),
  ];
  if (st.history.length > 1) kids.push(block(`人の数（この${kan(st.history.length)}年）`, popChart(st.history)));
  kids.push(block('仕事', h('ul', { class: 'items' },
    st.trades.filter((t) => t.count > 0 || t.apprentices > 0).map((t) =>
      h('li', null, `${t.name}　${kan(t.count)}人${t.apprentices ? `、見習い${kan(t.apprentices)}人` : ''}`)),
    st.missing_trades.map((t) => h('li', { class: 'k-storm' }, `この土地には、${t.name}がいない。`)))));
  const wc = st.wealth_classes;
  kids.push(block('家の暮らし向き', h('dl', { class: 'facts' },
    fact('裕福な家', `${kan(wc.rich)}軒`), fact('ゆとりのある家', `${kan(wc.comfortable)}軒`),
    fact('つましい家', `${kan(wc.modest)}軒`), fact('貧しい家', `${kan(wc.poor)}軒`))));
  if (st.notable.length) kids.push(block('名の通った人', h('ul', { class: 'items' },
    st.notable.map((n) => h('li', null, who(n.id, n.name), `（${kan(n.age)}）　${n.role}`)))));
  kids.push(block('道', h('ul', { class: 'items' },
    st.neighbours.map((n) => h('li', null, `${n.name}まで、歩いて${kan(n.days)}日。`)))));
  put(...kids);
}

function viewNotebook(put) {
  const entries = Object.values(S.notebook).sort((a, b) => b.day - a.day);
  if (!entries.length) {
    put(h('p', { class: 'lead', text: '覚え書きには、まだ誰の名もない。' }),
      h('p', { class: 'soft', text: '人の記録をひらいて「心に留める」と、ここに名が残る。その人のその後は、暮らしている土地を訪ねたときにだけ分かる。' }));
    return;
  }
  put(h('p', { class: 'lead', text: `心に留めた人は${kan(entries.length)}人。` }),
    h('p', { class: 'soft', text: 'ここにあるのは、最後に会ったときの姿だ。その後のことは、その土地を訪ねなければ分からない。' }),
    h('section', { class: 'block' }, h('ul', { class: 'items' }, entries.map((n) => {
      const li = h('li', { class: n.alive ? 'k-knot' : 'k-dusk' });
      const hereNow = n.place === here();
      li.append(hereNow ? who(n.id, n.name, !n.alive) : h('strong', { text: n.name }));
      if (!n.alive && n.died) li.append(`　${n.died.date}に${n.placeName}で亡くなった。享年${kan(n.died.age)}。`);
      else if (n.left) li.append(`　${n.left}に${n.placeName}を出て、よそへ行ったと聞いた。`);
      else {
        li.append(`　${n.label}。最後に会ったのは灯暦${yearKan(n.year)}年、${n.placeName}で。そのとき${kan(n.age)}歳。`);
        if (n.moved) li.append(`その後、${n.moved}へ移ったと聞いた。`);
      }
      li.append(' ', h('button', { type: 'button', class: 'quiet', text: '覚え書きから外す', onclick: () => { delete S.notebook[n.id]; writeSave(); renderView(); } }));
      return li;
    }))));
}

async function viewWorld(put) {
  const sum = S.sum;
  const fact = (k, v) => h('div', null, h('dt', { text: k }), h('dd', { text: v }));
  const big = await ask({ cmd: 'chronicle', min_sig: 3, limit: 40 });
  const report = h('pre', { class: 'report', hidden: true });
  const armed = { on: false };
  const reset = h('button', { type: 'button', id: 'world-reset', text: 'この世界を終えて、新しい世界を始める' });
  reset.addEventListener('click', () => {
    if (!armed.on) { armed.on = true; reset.textContent = 'ほんとうに終える（いまの世界は消えます）'; reset.classList.add('primary'); return; }
    try { localStorage.removeItem(SAVE_KEY); } catch (e) { /* 保存できない環境 */ }
    showStart();
  });
  put(
    h('p', { class: 'lead', text: 'ここは作り手用ののぞき窓。魔法使い本人には知りようのないことも見える。' }),
    S.canSave ? null : h('p', { class: 'small', text: 'この画面では進み具合を保存できません。ページを閉じると、世界は最初からになります。' }),
    block('世界ぜんたい', h('dl', { class: 'facts' },
      fact('生きている人', String(sum.population)), fact('これまでに生きた人', String(sum.persons_ever)),
      fact('土地', String(sum.settlements)), fact('家', String(sum.households)),
      fact('記録された出来事', String(sum.events)), fact('旅を始めてから', `${sum.play_years}年と${sum.play_days % 360}日`),
      fact('世界の番号', String(sum.seed)))),
    block('土地ごと', h('div', { class: 'tablewrap' }, h('table', { class: 'list' },
      h('thead', null, h('tr', null, h('th', { text: '土地' }), h('th', { class: 'num', text: '人' }), h('th', { class: 'num', text: '家' }), h('th', { class: 'num', text: '豊かさ' }), h('th', { text: '' }))),
      h('tbody', null, S.map.settlements.map((p) => h('tr', null,
        h('td', { text: p.name }), h('td', { class: 'num', text: String(p.pop) }), h('td', { class: 'num', text: String(p.households) }),
        h('td', { class: 'num', text: String(p.prosperity) }), h('td', { class: 'small', text: p.shortage ? '食べ物が足りない' : '' }))))))),
    block('世界じゅうの大きな出来事（新しい順）', h('ul', { class: 'items' }, big.events.slice().reverse().map((e) => {
      const li = h('li', { class: KIND_CLASS[e.kind] || null }, h('span', { class: 'when', text: e.date }), e.text);
      if (e.actors.length) { li.dataset.person = e.actors[0]; li.dataset.open = ''; li.dataset.omni = ''; li.tabIndex = 0; }
      return li;
    }))),
    block('検査', h('div', { class: 'row' },
      h('button', { type: 'button', id: 'world-metrics', text: '人口や寿命の統計を出す', onclick: async () => {
        const m = await ask({ cmd: 'metrics' });
        report.hidden = false;
        report.textContent = m.report + (m.band_failures.length ? `\n\n範囲外：\n${m.band_failures.join('\n')}` : '\n\nすべて想定の範囲内');
      } })), report),
    block('やり直す', h('div', { class: 'row' }, reset)));
}

// ── 人の記録 ──

async function openPerson(id, omni, keepTrail) {
  if (!keepTrail) S.trail.push({ id, omni });
  const p = await ask({ cmd: 'person', id });
  const body = $('#drawer-body');
  const homeId = p.home ? p.home.id : null;
  const near = omni || homeId === here();
  const ref = (r) => (r ? who(r.id, r.name, !r.alive) : null);
  const kids = [h('h2', { text: p.name })];

  if (!near) {
    kids.push(
      h('p', { class: 'soft', text: p.alive ? `${p.home ? p.home.name : 'よその土地'}に暮らしていると聞く。` : `${p.home ? p.home.name : 'よその土地'}の人。すでに亡くなったと聞く。` }),
      h('p', { text: 'くわしいことは、その土地を訪ねなければ分からない。' }));
  } else {
    const status = p.alive
      ? (p.left ? `${p.left.date}に土地を出て、よそへ行った。` : `${p.label}。${kan(p.age)}歳。${p.health.text}。`)
      : `${p.died.date}、${p.died.cause_name}で亡くなった。享年${kan(p.died.age)}。`;
    kids.push(h('p', { class: 'soft', text: status }));
    if (p.traits_text.length) kids.push(h('div', { class: 'tags' }, p.traits_text.map((t) => h('span', { text: t }))));
    if (p.epitaph) kids.push(h('p', { class: 'epitaph', text: p.epitaph }));
    const pinned = Boolean(S.notebook[p.id]);
    kids.push(h('div', { class: 'row', style: 'margin-top:14px' },
      h('button', { type: 'button', id: 'pin', class: pinned ? '' : 'primary', text: pinned ? '覚え書きから外す' : '心に留める', onclick: () => {
        if (S.notebook[p.id]) delete S.notebook[p.id]; else S.notebook[p.id] = snapshot(p);
        writeSave();
        openPerson(p.id, omni, true);
        if (S.view === 'notebook' || S.view === 'today') renderView();
      } })));
    kids.push(h('section', { class: 'block bio' }, h('h2', { text: '歩み' }), p.biography.map((t) => h('p', { text: t }))));

    const kin = h('dl', { class: 'kin' });
    const row = (k, v) => { if (v && (!Array.isArray(v) || v.length)) kin.append(h('dt', { text: k }), h('dd', null, v)); };
    const many = (list) => list.flatMap((r, i) => (i ? ['、', ref(r)] : [ref(r)]));
    row('父', ref(p.father)); row('母', ref(p.mother)); row('連れ合い', ref(p.spouse));
    if (p.betrothed) row('許婚', [ref(p.betrothed.to), `（祝言は${p.betrothed.wedding_date}）`]);
    row('子', many(p.children)); row('きょうだい', many(p.siblings));
    if (kin.children.length) kids.push(block('身内', kin));

    if (p.household && p.household.live) {
      kids.push(block('ともに暮らす家', h('p', { class: 'small', text: `${p.household.wealth_class_name}家。畑${kan(p.household.plots)}枚。` }),
        h('ul', { class: 'items' }, p.household.members.filter((m) => m.alive).map((m) =>
          h('li', null, who(m.id, m.name), `　${m.relation ? `${m.relation}、` : ''}${kan(m.age)}歳`)))));
    }
  }
  body.replaceChildren(...kids);
  body.scrollTop = 0;
  $('#drawer-prev').disabled = S.trail.length < 2;
  $('#drawer').hidden = false;
  $('#drawer-back').hidden = false;
}

function closeDrawer() {
  S.trail = [];
  $('#drawer').hidden = true;
  $('#drawer-back').hidden = true;
}

// ───────── すること ─────────

async function pass(days) {
  if (S.busy || days < 1) return;
  setBusy(true, '時が流れている……');
  try {
    const chunk = days > 720 ? 360 : days;
    const kept = [];
    let hidden = 0;
    const minLocal = days <= 30 ? 1 : 2;
    for (let left = days; left > 0;) {
      const n = Math.min(left, chunk);
      const r = await ask({ cmd: 'wait', days: n });
      for (const item of r.news) {
        if (!item.local || item.sig >= minLocal) kept.push(item); else hidden++;
      }
      hidden += r.omitted;
      left -= n;
      $('#busy').textContent = `時が流れている……　${r.date}`;
    }
    record(['w', days]);
    S.passed = { days, news: kept, hidden };
    S.road = null;
    await refresh();
    $('#scroll').scrollTop = 0;
  } catch (e) { fail(e); }
  setBusy(false);
}

async function walk(path) {
  if (S.busy) return;
  setBusy(true, '歩いている……');
  try {
    const road = [];
    for (const to of path) {
      const r = await ask({ cmd: 'travel', to });
      road.push(...r.road);
      record(['t', to]);
    }
    S.road = road; S.passed = null; S.pick = null; S.reunions = {}; S.view = 'today';
    await refresh();
    $('#scroll').scrollTop = 0;
  } catch (e) { fail(e); }
  setBusy(false);
}

// ───────── 操作を受ける ─────────

$('#tabs').addEventListener('click', (e) => {
  const b = e.target.closest('button[data-view]');
  if (!b || !S.sum) return;
  S.view = b.dataset.view;
  for (const x of document.querySelectorAll('#tabs button')) x.setAttribute('aria-current', String(x === b));
  renderView();
  $('#scroll').scrollTop = 0;
});
$('#time-buttons').addEventListener('click', (e) => {
  const b = e.target.closest('button[data-days]');
  if (b) pass(Number(b.dataset.days));
});
$('#pass-form').addEventListener('submit', (e) => {
  e.preventDefault();
  const years = Math.max(1, Math.min(300, Math.floor(Number($('#pass-years').value) || 0)));
  pass(years * 360);
});
function activate(target) {
  const spotEl = target.closest('[data-spot]');
  if (spotEl) {
    const id = Number(spotEl.dataset.spot);
    S.pick = id === here() ? null : id;
    renderMap(); renderDest();
    return true;
  }
  const personEl = target.closest('[data-person]');
  if (personEl) {
    const inDrawer = Boolean(personEl.closest('#drawer'));
    const omni = inDrawer ? Boolean(S.trail.length && S.trail[S.trail.length - 1].omni) : 'omni' in personEl.dataset;
    openPerson(Number(personEl.dataset.person), omni)
      .catch((err) => { $('#busy').textContent = err.message; });
    return true;
  }
  return false;
}
document.addEventListener('click', (e) => { activate(e.target); });
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !$('#drawer').hidden) { closeDrawer(); return; }
  if ((e.key === 'Enter' || e.key === ' ') && e.target.matches('[data-person], [data-spot]')) {
    e.preventDefault();
    activate(e.target);
  }
});
$('#drawer-close').addEventListener('click', closeDrawer);
$('#drawer-back').addEventListener('click', closeDrawer);
$('#drawer-prev').addEventListener('click', () => {
  if (S.trail.length < 2) return;
  S.trail.pop();
  const prev = S.trail[S.trail.length - 1];
  openPerson(prev.id, prev.omni, true);
});

// ───────── 起動 ─────────

const saved = readSave();
if (saved && saved.v === 1 && saved.seed) resume(saved); else showStart();
