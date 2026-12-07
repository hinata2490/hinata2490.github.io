// うたかた — 遊ぶ画面。
// 世界の事実はすべて kernel.wasm（worker.js 経由）から受け取る。この画面は事実を作らず、
// カーネルの言葉を、絵と読みものと手ざわりに置き直すだけ。
// 開発者用の観測画面は index.html（のぞき窓）。こちらは遊ぶ人のための画面。
'use strict';

const SAVE_KEY = 'utakata.play.v1';
const $ = (sel, root) => (root || document).querySelector(sel);

// ════════════════════════════════════════════════════════════════════ 小道具

function h(tag, attrs, ...kids) {
  const el = document.createElement(tag);
  if (attrs) {
    for (const [k, v] of Object.entries(attrs)) {
      if (v === null || v === undefined || v === false) continue;
      if (k === 'class') el.className = v;
      else if (k === 'text') el.textContent = v;
      else if (k === 'style') el.style.cssText = v;
      else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
      else el.setAttribute(k, v === true ? '' : v);
    }
  }
  for (const kid of kids.flat(3)) {
    if (kid === null || kid === undefined || kid === false) continue;
    el.append(kid);
  }
  return el;
}
const SVG_NS = 'http://www.w3.org/2000/svg';
function s(tag, attrs, ...kids) {
  const el = document.createElementNS(SVG_NS, tag);
  if (attrs) for (const [k, v] of Object.entries(attrs)) if (v !== null && v !== undefined) el.setAttribute(k, v);
  for (const kid of kids.flat()) if (kid !== null && kid !== undefined) el.append(kid);
  return el;
}

/** 数を漢数字に（三十三、二百五十一）。 */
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
const given = (name) => String(name || '').split('・')[0];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
const SLOT_WORD = { morning: '朝', midday: '昼', evening: '夕暮れ', night: '夜更け' };
const SLOT_TIME = { morning: 'dawn', midday: 'day', evening: 'dusk', night: 'night' };
const SEASON_KEY = { 春: 'spring', 夏: 'summer', 秋: 'autumn', 冬: 'winter' };
const KIND_WORD = { town: '町', village: '村', hamlet: '里' };
/** 「穂の月二日、」のような書き出しを落とす（日付は見出しにある）。 */
const undate = (t) => String(t || '').replace(/^(灯暦[^、]*年\s*)?[^、。]{1,8}の月[^、。]{1,5}日、/, '');
function hashStr(str) {
  let x = 2166136261 >>> 0;
  for (let i = 0; i < str.length; i++) x = Math.imul(x ^ str.charCodeAt(i), 16777619);
  return x >>> 0;
}

// ════════════════════════════════════════════════════════════════════ カーネルとの往復

// ふつうは worker.js（同じ場所の kernel.wasm を読む）。それが使えない置き場所（サンドボックスの iframe など）では、
// kernel.wasm.js（同じ中身を文字にしたもの）を script で読み、その場で作った worker か、ページ自身で動かす。
function bindKernel(instance) {
  const ex = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const panicMessage = () => dec.decode(new Uint8Array(ex.memory.buffer, ex.uk_panic_ptr(), ex.uk_panic_len()));
  return (request) => {
    const bytes = enc.encode(JSON.stringify(request));
    const ptr = ex.uk_alloc(bytes.length);
    new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
    let len;
    try { len = ex.uk_call(ptr, bytes.length); } catch (e) { throw new Error(`kernel panic: ${panicMessage() || e.message}`); }
    ex.uk_free(ptr, bytes.length);
    return JSON.parse(dec.decode(new Uint8Array(ex.memory.buffer, ex.uk_out_ptr(), len)));
  };
}
function inlineWorkerMain() {
  let call = null;
  const waiting = [];
  onmessage = async (e) => {
    if (e.data && e.data.wasm) {
      const { instance } = await WebAssembly.instantiate(e.data.wasm, {});
      call = bindKernel(instance);
      for (const m of waiting.splice(0)) onmessage({ data: m });
      return;
    }
    if (!call) { waiting.push(e.data); return; }
    const { id, req } = e.data;
    try { postMessage({ id, res: call(req) }); } catch (err) { postMessage({ id, error: String(err && err.message || err) }); }
  };
}

const Kernel = {
  seq: 0, pending: new Map(), post: null, bytes: null, mode: null,
  receive(d) {
    const p = this.pending.get(d.id);
    this.pending.delete(d.id);
    if (!p) return;
    if (d.error) p.reject(new Error(d.error)); else p.resolve(d.res);
  },
  failAll(msg) { for (const p of this.pending.values()) p.reject(new Error(msg)); this.pending.clear(); },
  /** worker.js で動くか、短く確かめる。 */
  tryFileWorker() {
    return new Promise((resolve) => {
      let w;
      try { w = new Worker('worker.js'); } catch (e) { resolve(null); return; }
      const t = setTimeout(() => { try { w.terminate(); } catch (e) { /* */ } resolve(null); }, 20000);
      w.onerror = (e) => { if (e && e.preventDefault) e.preventDefault(); clearTimeout(t); try { w.terminate(); } catch (er) { /* */ } resolve(null); };
      w.onmessage = (e) => {
        clearTimeout(t);
        if (e.data && e.data.id === 0 && e.data.res && e.data.res.ok) {
          w.onmessage = (ev) => this.receive(ev.data);
          w.onerror = (ev) => this.failAll((ev && ev.message) || 'worker error');
          resolve(w);
        } else { try { w.terminate(); } catch (er) { /* */ } resolve(null); }
      };
      w.postMessage({ id: 0, req: { cmd: 'ping' } });
    });
  },
  loadInlineBytes() {
    return new Promise((resolve, reject) => {
      if (window.UTAKATA_KERNEL_B64) { resolve(); return; }
      const sc = document.createElement('script');
      sc.src = 'kernel.wasm.js';
      sc.onload = () => resolve();
      sc.onerror = () => reject(new Error('kernel.wasm.js を読み込めませんでした'));
      document.head.append(sc);
    }).then(() => {
      const b = atob(window.UTAKATA_KERNEL_B64);
      const u = new Uint8Array(b.length);
      for (let i = 0; i < b.length; i++) u[i] = b.charCodeAt(i);
      window.UTAKATA_KERNEL_B64 = null;
      return u;
    });
  },
  async start() {
    const w = await this.tryFileWorker();
    if (w) { this.mode = 'worker'; this.post = (m) => w.postMessage(m); return; }
    this.bytes = await this.loadInlineBytes();
    try {
      const src = `'use strict';\n${bindKernel.toString()}\n(${inlineWorkerMain.toString()})();`;
      const bw = new Worker(URL.createObjectURL(new Blob([src], { type: 'text/javascript' })));
      bw.onmessage = (e) => this.receive(e.data);
      bw.onerror = (e) => this.failAll((e && e.message) || 'worker error');
      bw.postMessage({ wasm: this.bytes.slice().buffer });
      this.mode = 'inline-worker';
      this.post = (m) => bw.postMessage(m);
    } catch (e) {
      const { instance } = await WebAssembly.instantiate(this.bytes, {});
      const call = bindKernel(instance);
      this.mode = 'page';
      this.post = (m) => setTimeout(() => {
        try { this.receive({ id: m.id, res: call(m.req) }); } catch (err) { this.receive({ id: m.id, error: String(err && err.message || err) }); }
      }, 0);
    }
  },
};
Kernel.ready = Kernel.start();

function ask(req) {
  return Kernel.ready.then(() => new Promise((resolve, reject) => {
    const id = ++Kernel.seq;
    Kernel.pending.set(id, { resolve, reject });
    Kernel.post({ id, req });
  })).then((r) => {
    if (!r.ok) throw new Error(r.error);
    return r;
  });
}

/** kernel.wasm の指紋。カーネルが書き換えられたかを、正直に見分けるため。 */
async function kernelDigest() {
  try {
    await Kernel.ready;
    const buf = Kernel.bytes ? Kernel.bytes.buffer : await (await fetch('kernel.wasm')).arrayBuffer();
    if (window.crypto && crypto.subtle) {
      const d = new Uint8Array(await crypto.subtle.digest('SHA-256', buf));
      return Array.from(d.slice(0, 8), (b) => b.toString(16).padStart(2, '0')).join('');
    }
    const u = new Uint8Array(buf);
    let x = 2166136261 >>> 0;
    for (let i = 0; i < u.length; i += 7) x = Math.imul(x ^ u[i], 16777619);
    return 'f' + (x >>> 0).toString(16) + u.length.toString(16);
  } catch (e) { return 'unknown'; }
}

// ════════════════════════════════════════════════════════════════════ 状態と保存

const G = {
  seed: null,
  digest: null,
  journal: [],      // 世界を変えた要求の並び。これを再生すれば同じ世界に戻る（決定論）
  hash: null,       // 最後の state_hash
  deeds: [],        // あなたの術が残した出来事
  met: {},          // 言葉を交わした人：{ id: { name, label, place, day } }
  seen: {},         // 土地ごとに、最後にいた日
  sum: null, scene: null, map: null, magic: null, persona: null, grimoire: null,
  shot: 'approach', arriving: true, focus: false, castShot: null,
  talking: false,
  autoTalked: {},
  deedDay: {},
  labels: {},       // 人の呼び名（農婦のトミンカ）。scene.people に出ない人のぶん   // この滞在で、向こうから来た人
  busy: false,
  dev: /[?&]dev\b/.test(location.search),
  canSave: true,
};

/** この窓で、旅を覚えておけるか（サンドボックスの iframe などでは覚えられない）。 */
function storageWorks() {
  try { const k = SAVE_KEY + '.probe'; localStorage.setItem(k, '1'); localStorage.removeItem(k); return true; } catch (e) { return false; }
}

function readSave() {
  try { return JSON.parse(localStorage.getItem(SAVE_KEY)); } catch (e) { return null; }
}
function writeSave() {
  try {
    localStorage.setItem(SAVE_KEY, JSON.stringify({
      v: 1, seed: G.seed, digest: G.digest, journal: G.journal, hash: G.hash,
      day: G.sum ? G.sum.day : null, date: G.sum ? G.sum.date : null,
      deeds: G.deeds, deedDay: G.deedDay, met: G.met, seen: G.seen,
    }));
    G.canSave = true;
  } catch (e) { G.canSave = false; }
}

/** 世界を変える要求。成功したものだけを日誌に積み、保存する。 */
async function act(req) {
  const r = await ask(req);
  G.journal.push(req);
  try { G.hash = (await ask({ cmd: 'state_hash' })).hash; } catch (e) { /* 保存は続ける */ }
  writeSave();
  return r;
}

async function refresh(opts) {
  G.sum = await ask({ cmd: 'summary' });
  G.scene = await ask({ cmd: 'scene' });
  G.magic = await ask({ cmd: 'magic', omniscient: G.dev });
  if (!G.map || (opts && opts.map)) G.map = await ask({ cmd: 'map' });
  if (!G.persona) G.persona = await ask({ cmd: 'persona' });
  const want = [...(G.scene.approach || []).map((a) => a.person), ...(G.scene.mages || []).map((m) => m.person)];
  for (const id of want) {
    if (G.labels[id] || (G.scene.people || []).some((p) => p.id === id)) continue;
    try { G.labels[id] = (await ask({ cmd: 'person', id })).label; } catch (e) { /* 呼び名がなくても名で呼ぶ */ }
  }
  try { G.courts = (await ask({ cmd: 'court' })).courts || []; } catch (e) { G.courts = []; }
  if (!G.grimoire || (opts && opts.grimoire)) G.grimoire = (await ask({ cmd: 'grimoire' })).grimoire;
}

const here = () => G.sum.player.settlement;
const spot = (id) => G.map.settlements.find((x) => x.id === id);
const realmOf = (sp) => (G.map.realms.find((r) => r.id === sp.realm) || {}).name || '';

// ════════════════════════════════════════════════════════════════════ 絵：背景画の選び方

// 背景画の一覧。docs/backgrounds.md の手順で描かれた絵を取り込むとき、ここに名前を足す
// （拡張子なし。`{場面}_{季節}_{時刻}_{天気}`）。一覧にない絵は読みに行かないので、404 は出ない。
const ART = Object.assign({
  village_mtn: [],
}, window.UTAKATA_ART || {});
const ART_ROOT = 'art/bg/';
const ART_EXT = '.webp';
// 背景画の上の、灯りと煙の位置（絵ごとに、絵の幅・高さに対する割合）。絵が届いたら置く。
const ANCHORS = Object.assign({}, window.UTAKATA_ANCHORS || {});

const SHOTS = ['approach', 'street', 'threshold', 'field', 'shrine', 'graveyard', 'night_outside'];
const SEASONS = ['spring', 'summer', 'autumn', 'winter'];
const TIMES = ['dawn', 'day', 'dusk', 'night'];
// 欲しい場面の絵が無いとき、次に近い場面
const SHOT_FALLBACK = {
  threshold: ['threshold', 'street', 'approach'],
  street: ['street', 'approach'],
  field: ['field', 'approach'],
  shrine: ['shrine', 'street', 'approach'],
  graveyard: ['graveyard', 'approach'],
  night_outside: ['night_outside', 'approach'],
  approach: ['approach', 'street'],
};

function artSetFor(sp) {
  if (!sp) return 'village_mtn';
  if (sp.culture === 3) return 'elf';
  if (sp.kind === 'town') return 'town';
  return { mountain: 'village_mtn', river: 'village_river', forest: 'village_forest', plain: 'village_plain', coast: 'village_coast', hill: 'village_hill' }[sp.terrain] || 'village_plain';
}

/** いまの世界の状態から、見たい一枚の条件を決める。 */
function wantPicture() {
  const sc = G.scene, sp = spot(here());
  // すべてカーネルの欄から：季節は scene.season、空は sky_state、畑は fields、跡は marks
  const sky = sc.sky_state || {};
  const kseason = SEASON_KEY[sc.season] || 'summer';
  const season = sky.snow_lying ? 'winter' : kseason === 'winter' ? 'late' : kseason;
  const fields = sc.fields || {};
  let time = SLOT_TIME[sc.slot_key || sc.slot] || 'day';
  let shot = G.castShot || G.shot;
  if (G.talking) shot = 'threshold';
  const falling = ['rain', 'snow', 'hail'].includes(sky.falling) ? sky.falling : null;
  const weather = falling === 'rain' ? 'rain' : falling === 'hail' ? 'hail' : season === 'winter' ? 'snow' : 'clear';
  // いま傷んでいる畑：その年に打たれ（fields.struck_by）、まだ立ち直っていない（fields.recovered でない）
  const damage = fields.struck_by && !fields.recovered ? fields.struck_by : null;
  const marks = sc.marks || [];
  return {
    set: artSetFor(sp), shot, season, time, weather, falling,
    overcast: sky.cloud === 'overcast', wind: sky.wind || 'calm',
    fieldState: fields.state || 'growing', damage, plots: fields.plots || 0,
    burnt: marks.filter((m) => m.kind === 'burnt_house').map((m) => m.who),
    rebuilt: marks.filter((m) => m.kind === 'rebuilt_house').map((m) => m.who),
    flood: marks.some((m) => m.kind === 'flood_line'),
    graves: marks.filter((m) => m.kind === 'grave').length,
    terrain: sp ? sp.terrain : 'mountain', kind: sp ? sp.kind : 'village', culture: sp ? sp.culture : 0,
    households: sp ? sp.households : 60, seed: here() * 7919 + 17,
    fireflies: G.sum.month === 6 && (time === 'dusk' || time === 'night') && !falling,
    smoke: (time === 'dawn' || time === 'dusk' || season === 'winter' || season === 'late') && falling !== 'rain',
  };
}

/** 一覧にある絵のうち、いちばん近い一枚。無ければ null（コードで仮の風景を描く）。 */
function pickArt(w0) {
  const w = Object.assign({}, w0, { season: w0.season === 'late' ? 'winter' : w0.season });
  const list = ART[w.set] || [];
  if (!list.length) return null;
  const parsed = list.map((name) => {
    const m = name.match(/^(.+)_(spring|summer|autumn|winter)_(dawn|day|dusk|night)_(clear|rain|snow|hail)$/);
    return m ? { name, shot: m[1], season: m[2], time: m[3], weather: m[4] } : null;
  }).filter(Boolean);
  for (const shot of SHOT_FALLBACK[w.shot] || [w.shot]) {
    let best = null, bestCost = 1e9;
    for (const c of parsed) {
      if (c.shot !== shot) continue;
      const ds = Math.min(Math.abs(SEASONS.indexOf(c.season) - SEASONS.indexOf(w.season)), 4 - Math.abs(SEASONS.indexOf(c.season) - SEASONS.indexOf(w.season)));
      const dt = Math.abs(TIMES.indexOf(c.time) - TIMES.indexOf(w.time));
      const snowWrong = (c.weather === 'snow') !== (w.weather === 'snow') ? 6 : 0;
      const cost = ds * 4 + dt * 3 + (c.weather === w.weather ? 0 : 2) + snowWrong;
      if (cost < bestCost) { bestCost = cost; best = c; }
    }
    if (best) return best;
  }
  return null;
}

// ════════════════════════════════════════════════════════════════════ 絵：仮の風景（コードで描く）
// 背景画が届くまでの代わり。油彩の静かな風景を、色の層と筆あとで描く。
// 家はヨーロッパの山村（石の一階、急な屋根）。木版画の日本家屋は使わない。

const Painter = (() => {
  function rng(seed) {
    let st = (seed >>> 0) || 1;
    const f = () => {
      st = (st + 0x6D2B79F5) >>> 0;
      let t = st;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    f.r = (a, b) => a + (b - a) * f();
    f.pick = (arr) => arr[Math.floor(f() * arr.length)];
    return f;
  }
  function noise1(r) {
    const T = new Float32Array(512);
    for (let i = 0; i < 512; i++) T[i] = r();
    return (x) => {
      const i = Math.floor(x), f = x - i, a = T[i & 511], b = T[(i + 1) & 511];
      return a + (b - a) * f * f * (3 - 2 * f);
    };
  }
  function fbm(n, x, o) {
    let sum = 0, amp = 0.5, fr = 1, norm = 0;
    for (let i = 0; i < (o || 4); i++) { sum += amp * n(x * fr + i * 17.3); norm += amp; amp *= 0.5; fr *= 2.1; }
    return sum / norm;
  }
  const hex = (c) => typeof c === 'string' ? [parseInt(c.slice(1, 3), 16), parseInt(c.slice(3, 5), 16), parseInt(c.slice(5, 7), 16)] : c;
  const mix = (a, b, t) => { a = hex(a); b = hex(b); return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]; };
  const mul = (a, k) => { a = hex(a); return [a[0] * k, a[1] * k, a[2] * k]; };
  const css = (c, al) => { c = hex(c); const v = c.map((x) => Math.round(clamp(x, 0, 255))); return al === undefined ? `rgb(${v[0]},${v[1]},${v[2]})` : `rgba(${v[0]},${v[1]},${v[2]},${al})`; };

  const SKY = {
    dawn: { top: '#56678a', mid: '#a7a5b8', low: '#efcaa0', sun: '#ffdcae', sx: 0.2, sy: 0.43, amb: '#c4a99f', ambK: 0.16, dark: 0.1, rim: '#ffd6a0' },
    day: { top: '#5d86b2', mid: '#a3bfd8', low: '#e3e6dd', sun: '#fff7e2', sx: 0.72, sy: 0.08, amb: '#ffffff', ambK: 0, dark: 0, rim: '#fff4dc' },
    dusk: { top: '#2c3457', mid: '#7a6184', low: '#eda468', sun: '#ffb468', sx: 0.8, sy: 0.47, amb: '#5a4262', ambK: 0.3, dark: 0.26, rim: '#ffb878' },
    night: { top: '#070b17', mid: '#131c33', low: '#2a3550', sun: '#d5ddf2', sx: 0.64, sy: 0.14, amb: '#141d36', ambK: 0.62, dark: 0.56, rim: '#aebbe0' },
  };
  const LAND = {
    spring: { field: ['#93b05a', '#a9c46c', '#7f9c4c'], meadow: '#7f9a4e', forest: '#3f5c3e', far: '#5c7a6a', deciduous: '#6f8f4a', bloom: '#efe2e4', rock: '#8a8a86', snow: 0.15 },
    summer: { field: ['#8fa650', '#a1b35c', '#7f9a48'], meadow: '#6e8742', forest: '#344d34', far: '#55705f', deciduous: '#4d6a39', bloom: null, rock: '#8f8a80', snow: 0.05 },
    autumn: { field: ['#c8a362', '#b98d4e', '#d4b277'], meadow: '#8f8a4c', forest: '#3e4a34', far: '#6b6f5c', deciduous: '#b8742f', bloom: null, rock: '#8d8478', snow: 0.12 },
    late: { field: ['#8a7a5e', '#7d6f56', '#938466'], meadow: '#7a7656', forest: '#33403a', far: '#6a6f6c', deciduous: '#6a6058', bloom: null, rock: '#86827c', snow: 0.3 },
    winter: { field: ['#e8ebee', '#dde2e8', '#f1f2f1'], meadow: '#dfe4e9', forest: '#2e3a3a', far: '#7b8796', deciduous: '#6a6058', bloom: null, rock: '#7d8088', snow: 1 },
  };

  function paint(cv, P) {
    const W = cv.width, H = cv.height, A = W / H;
    const g = cv.getContext('2d');
    const r = rng(P.seed + hashStr(P.shot));
    const rr = rng(P.seed);                      // 場所そのもの（山の形・村の位置）は場面が違っても同じ
    const SK = Object.assign({}, SKY[P.time]);
    const LD = LAND[P.season];
    const overcast = P.weather === 'rain' || P.overcast;
    if (overcast) {
      SK.top = mix(SK.top, '#5b636e', 0.7); SK.mid = mix(SK.mid, '#8d949b', 0.7); SK.low = mix(SK.low, '#aab0b1', 0.7);
      SK.sun = mix(SK.sun, '#c8ccd0', 0.8); SK.ambK = Math.max(SK.ambK, 0.2); SK.amb = mix(SK.amb, '#7d858c', 0.6);
    }
    if (P.weather === 'hail') { SK.top = mix(SK.top, '#6b7480', 0.45); SK.mid = mix(SK.mid, '#a3a9ae', 0.4); }
    const haze = mix(SK.low, SK.mid, 0.25);
    const tone = (c, depth) => {
      const far = mix(haze, SK.mid, clamp((depth - 0.4) * 1.4, 0, 0.7));
      let x = mix(c, far, clamp(depth, 0, 1) * (P.weather === 'rain' ? 0.85 : 0.62));
      x = mix(x, SK.amb, SK.ambK);
      return mul(x, 1 - SK.dark);
    };
    const night = P.time === 'night';
    const out = { lamps: [], smokes: [], houses: [], horizon: 0.5 };

    g.setTransform(H, 0, 0, H, 0, 0);
    // ── 空
    const yH = { approach: 0.5, night_outside: 0.52, street: 0.47, threshold: 0.47, field: 0.44, shrine: 0.5, graveyard: 0.5 }[P.shot] || 0.5;
    out.horizon = yH;
    const sky = g.createLinearGradient(0, 0, 0, yH + 0.1);
    sky.addColorStop(0, css(SK.top)); sky.addColorStop(0.55, css(SK.mid)); sky.addColorStop(1, css(SK.low));
    g.fillStyle = sky; g.fillRect(0, 0, A, 1);
    // 日・月の光
    const sx = SK.sx * A, sy = SK.sy;
    const glow = g.createRadialGradient(sx, sy, 0, sx, sy, night ? 0.35 : 0.7);
    glow.addColorStop(0, css(SK.sun, night ? 0.35 : overcast ? 0.15 : 0.55)); glow.addColorStop(1, css(SK.sun, 0));
    g.fillStyle = glow; g.fillRect(0, 0, A, 1);
    if (night && P.weather !== 'rain') {
      // 星
      const sr = rng(P.seed + 99);
      for (let i = 0; i < 260 * A; i++) {
        const x = sr() * A, y = Math.pow(sr(), 1.6) * yH * 0.95, m = sr();
        g.fillStyle = css('#e8ecff', 0.25 + m * 0.6 * (1 - y / yH));
        g.beginPath(); g.arc(x, y, 0.0006 + m * m * 0.0016, 0, Math.PI * 2); g.fill();
      }
      g.fillStyle = css('#eef2ff', 0.92); g.beginPath(); g.arc(sx, sy, 0.018, 0, Math.PI * 2); g.fill();
    }
    // 雲：小さく描いて拡げる（にじみ）
    {
      const cw = 220, ch = Math.round(220 / A);
      const c2 = document.createElement('canvas'); c2.width = cw; c2.height = ch;
      const q = c2.getContext('2d'); q.setTransform(ch, 0, 0, ch, 0, 0);
      const cr = rng(P.seed + 7 + P.season.length);
      const n = P.weather === 'rain' ? 14 : night ? 4 : 7;
      for (let i = 0; i < n; i++) {
        const cx = cr() * A, cy = cr.r(0.06, yH * 0.75), len = cr.r(0.15, 0.5), th = cr.r(0.012, 0.035) * (P.weather === 'rain' ? 2.2 : 1);
        const top = mix(SK.low, '#ffffff', night ? 0 : 0.35), bot = mix(SK.mid, SK.top, 0.35);
        for (let k = 0; k < 6; k++) {
          const u = k / 5, x = cx + (u - 0.5) * len * 0.8 + cr.r(-0.02, 0.02), y = cy + cr.r(-0.5, 0.5) * th;
          const rad = th * (1 + Math.sin(u * Math.PI) * 1.6);
          q.save(); q.translate(x, y); q.scale(3.2, 1);
          const cg = q.createRadialGradient(0, -rad * 0.25, 0, 0, 0, rad);
          cg.addColorStop(0, css(mix(top, SK.sun, P.time === 'dusk' || P.time === 'dawn' ? 0.4 : 0.05), night ? 0.06 : 0.3));
          cg.addColorStop(0.55, css(mix(top, bot, 0.5), night ? 0.04 : 0.16)); cg.addColorStop(1, css(bot, 0));
          q.fillStyle = cg; q.beginPath(); q.arc(0, 0, rad, 0, Math.PI * 2); q.fill();
          q.restore();
        }
      }
      g.save(); g.setTransform(1, 0, 0, 1, 0, 0); g.imageSmoothingQuality = 'high'; g.drawImage(c2, 0, 0, W, H); g.restore();
    }

    // ── 山なみ
    const terr = P.terrain;
    const amp = { mountain: 1, hill: 0.45, forest: 0.4, river: 0.35, plain: 0.22, coast: 0.3 }[terr] || 0.4;
    const ridges = [
      { d: 0.9, base: yH - 0.02, a: 0.2 * amp, f: 2.4, col: mix('#6f7a8e', LD.rock, 0.3), snow: amp > 0.8 ? 1 : 0, peaks: true },
      { d: 0.68, base: yH + 0.012, a: 0.1 * amp, f: 3.4, col: mix(LD.far, '#5d6a72', 0.35), snow: amp > 0.8 && P.season === 'winter' ? 0.7 : 0 },
      { d: 0.45, base: yH + 0.04, a: 0.05 * Math.max(amp, 0.5), f: 4.6, col: LD.forest, trees: true },
    ];
    if (P.shot === 'street' || P.shot === 'threshold') { ridges[0].a *= 1.25; ridges[1].a *= 1.2; }
    const rn = noise1(rng(P.seed + 3));
    ridges.forEach((R, ri) => {
      const pts = [];
      const N = 160;
      const peakX = 0.3 + rr() * 0.4;
      for (let i = 0; i <= N; i++) {
        const x = (i / N) * (A + 0.2) - 0.1;
        let y = R.base - R.a * Math.pow(fbm(rn, x * R.f + ri * 11.7, 5), 1.6) * 2.4;
        if (R.peaks && amp > 0.8) {
          // 尖った峰がいくつか（ひとつの円錐にしない）
          for (let k = 0; k < 3; k++) {
            const px = (peakX + k * 0.31) % 1, w = 0.05 + ((k * 37) % 5) * 0.012;
            y -= R.a * (0.55 - k * 0.12) * Math.max(0, 1 - Math.abs(x / A - px) / w) ** 1.3;
          }
        }
        pts.push([x, y]);
      }
      const path = new Path2D();
      path.moveTo(-0.1, 1.2);
      pts.forEach(([x, y]) => path.lineTo(x, y));
      path.lineTo(A + 0.1, 1.2); path.closePath();
      const top = Math.min(...pts.map((p) => p[1]));
      const lg = g.createLinearGradient(0, top, 0, R.base + 0.08);
      const base = tone(R.col, R.d);
      lg.addColorStop(0, css(mix(base, SK.rim, P.time === 'dusk' || P.time === 'dawn' ? 0.18 : 0.04)));
      lg.addColorStop(1, css(mix(base, haze, 0.35)));
      g.fillStyle = lg; g.fill(path);
      // 岩肌の筆あと（斜面にそって）
      if (!R.trees) brush(g, path, [mul(base, 0.9), mix(base, SK.rim, 0.1), mul(base, 1.05)], 380 * A, 0.005, 0.018, r, Math.PI * 0.7, top, R.base + 0.04, 0.16);
      // 雪の冠：雪線より上の稜線から、下へ不揃いに
      if (R.snow > 0) {
        const lineY = R.base - R.a * (P.season === 'winter' ? 0.2 : P.season === 'summer' ? 1.25 : 0.8);
        const sc = tone(night ? '#c4cee4' : '#f2f0ea', R.d * 0.55);
        const snow = new Path2D();
        snow.moveTo(pts[0][0], pts[0][1]);
        for (const [x, y] of pts) snow.lineTo(x, y);
        for (let i = pts.length - 1; i >= 0; i--) {
          const [x, y] = pts[i];
          const depth = Math.max(0, lineY - y) * (0.55 + 0.45 * rn(x * 23 + 5)) * R.snow;
          snow.lineTo(x, y + depth);
        }
        snow.closePath();
        g.fillStyle = css(sc, 0.9); g.fill(snow);
        brush(g, snow, [mul(sc, 0.82), mix(sc, '#9fb0cc', 0.3)], 260 * A, 0.004, 0.02, r, Math.PI * 0.6, top, lineY + 0.02, 0.4);
      }
      // 森の稜線
      if (R.trees) {
        const tc = tone(P.season === 'winter' ? '#2a3434' : LD.forest, R.d - 0.1);
        g.fillStyle = css(mul(tc, 0.92));
        for (let i = 0; i < pts.length; i += 2) {
          const [x, y] = pts[i];
          if (r() < 0.35) continue;
          const tx = x + r.r(-0.01, 0.01), th = r.r(0.008, 0.02), tw = th * 0.28;
          g.beginPath(); g.moveTo(tx, y - th + 0.006); g.lineTo(tx + tw, y + 0.012); g.lineTo(tx - tw, y + 0.012); g.closePath(); g.fill();
        }
        brush(g, path, [mul(tc, 0.75), mul(tc, 1.1), mix(tc, haze, 0.2)], 700 * A, 0.004, 0.012, r, Math.PI / 2, R.base - 0.1, R.base + 0.12);
        if (P.season === 'winter') brush(g, path, [tone('#e6ebf0', 0.5)], 250 * A, 0.002, 0.006, r, 0, R.base - 0.08, R.base + 0.1, 0.5);
      }
      g.restore();
    });

    // ── 中景：村のある斜面、または町の地面
    const vill = { x0: 0.38 * A, x1: 0.94 * A, y0: yH + 0.035, y1: yH + 0.14 };
    if (P.shot === 'street' || P.shot === 'threshold') {
      paintStreet(g, P, { A, yH, tone, LD, SK, r, rr, out, haze, night });
    } else {
      // 斜面と段々畑
      const slope = new Path2D();
      slope.moveTo(-0.1, yH + 0.12);
      for (let i = 0; i <= 40; i++) {
        const x = -0.1 + (i / 40) * (A + 0.2);
        const y = yH + 0.03 + 0.05 * Math.sin(x * 2.2 + rr() * 0.01) * 0.6 + (x < vill.x0 ? (vill.x0 - x) * 0.09 : 0) - (x > vill.x0 ? 0.012 : 0);
        slope.lineTo(x, y);
      }
      slope.lineTo(A + 0.1, 1.2); slope.lineTo(-0.1, 1.2); slope.closePath();
      g.fillStyle = css(tone(LD.meadow, 0.35)); g.fill(slope);
      g.save(); g.clip(slope);
      // 段々の帯
      const fieldTop = yH + 0.06;
      const bands = P.shot === 'field' ? 14 : 9;
      for (let b = 0; b < bands; b++) {
        const y0 = fieldTop + Math.pow(b / bands, 1.4) * (P.shot === 'field' ? 0.56 : 0.3);
        const y1 = fieldTop + Math.pow((b + 1) / bands, 1.4) * (P.shot === 'field' ? 0.56 : 0.3);
        const col = tone(fieldColour(P, LD, b), 0.4 - b * 0.03);
        const band = new Path2D();
        const wob = (x) => Math.sin(x * 3.1 + b * 1.7) * 0.006 + Math.sin(x * 7.3 + b) * 0.003;
        band.moveTo(-0.1, y0 + wob(-0.1));
        for (let i = 0; i <= 30; i++) { const x = -0.1 + (i / 30) * (A + 0.2); band.lineTo(x, y0 + wob(x)); }
        for (let i = 30; i >= 0; i--) { const x = -0.1 + (i / 30) * (A + 0.2); band.lineTo(x, y1 + wob(x)); }
        band.closePath();
        g.fillStyle = css(col); g.fill(band);
        // 段の石垣（明るい縁と影）
        g.strokeStyle = css(mul(col, 0.72), 0.8); g.lineWidth = 0.0025 + b * 0.0004;
        g.beginPath(); for (let i = 0; i <= 30; i++) { const x = -0.1 + (i / 30) * (A + 0.2); i ? g.lineTo(x, y1 + wob(x)) : g.moveTo(x, y1 + wob(x)); } g.stroke();
        const stroke = P.season === 'winter' ? [mix(col, '#c4cfdc', 0.4), mix(col, '#ffffff', 0.4)] : [mul(col, 0.88), mix(col, SK.rim, 0.15), mul(col, 1.08)];
        brush(g, band, stroke, (180 + b * 30) * A * (P.shot === 'field' ? 1.6 : 1), 0.002 + b * 0.0004, 0.006 + b * 0.0014, r, P.season === 'winter' ? 0 : Math.PI / 2, y0 - 0.01, y1 + 0.02, 0.55);
        if (P.damage === 'hail') { // 打ち倒された麦、溜まった雹
          brush(g, band, [mul(col, 0.62)], 70 * A, 0.004, 0.02, r, 0.15, y0, y1, 0.6);
          g.fillStyle = css('#f1f3f5', 0.85);
          g.globalAlpha = 0.55; for (let i = 0; i < 26 * A; i++) { const x = r() * A, y = r.r(y1 - (y1 - y0) * 0.35, y1); g.beginPath(); g.ellipse(x, y, 0.004 + r() * 0.006, 0.0012, 0, 0, Math.PI * 2); g.fill(); } g.globalAlpha = 1;
        }
      }
      g.restore();
      // 村
      paintVillage(g, P, { A, yH, tone, LD, SK, r, rr, out, haze, night, vill });
      // 道
      paintRoad(g, P, { A, yH, tone, LD, SK, r, out, vill });
    }

    // ── 前景
    paintForeground(g, P, { A, yH, tone, LD, SK, r, rr, out, haze, night });

    // ── 霧・もや
    if (P.time === 'dawn' || P.weather === 'rain') {
      const mg = g.createLinearGradient(0, yH - 0.04, 0, yH + 0.12);
      mg.addColorStop(0, css(haze, 0)); mg.addColorStop(0.5, css(mix(haze, '#ffffff', 0.2), P.weather === 'rain' ? 0.45 : 0.35)); mg.addColorStop(1, css(haze, 0));
      g.fillStyle = mg; g.fillRect(0, yH - 0.04, A, 0.16);
    }
    // ── 光の色をひと刷毛
    g.setTransform(1, 0, 0, 1, 0, 0);
    if (P.time === 'dusk' || P.time === 'dawn') {
      const lg = g.createRadialGradient(sx * H, sy * H, 0, sx * H, sy * H, W * 0.9);
      lg.addColorStop(0, css(SK.rim, 0.22)); lg.addColorStop(1, css(SK.rim, 0));
      g.globalCompositeOperation = 'soft-light'; g.fillStyle = lg; g.fillRect(0, 0, W, H); g.globalCompositeOperation = 'source-over';
    }
    // ── 画布の目
    g.globalCompositeOperation = 'overlay';
    g.globalAlpha = 0.13;
    g.fillStyle = g.createPattern(grainTile(), 'repeat');
    g.fillRect(0, 0, W, H);
    g.globalAlpha = 1; g.globalCompositeOperation = 'source-over';
    // 灯りと煙の位置は、画面の割合で返す
    out.lamps = out.lamps.map((l) => ({ x: l.x / A, y: l.y, w: l.w / A, h: l.h, s: l.s }));
    out.smokes = out.smokes.map((m) => ({ x: m.x / A, y: m.y, s: m.s }));
    out.houses = out.houses.map((o) => ({ x: o.x / A, y: o.y, top: o.top, w: o.w / A, lamps: o.lamps, burnt: o.burnt }));
    return out;
  }

  /** 畑の色：月の熟れ具合と、カーネルの scene.trouble（干ばつ・胴枯れ・霜・洪水）。 */
  function fieldColour(P, LD, b) {
    let c = LD.field[b % 3];
    const green = ['#8fa650', '#a1b35c', '#7f9a48'][b % 3], gold = ['#cdae5e', '#d8bc6c', '#c2a050'][b % 3];
    const earth = ['#7d6a52', '#8a765c', '#725f49'][b % 3], stubble = ['#cdbb8c', '#c4b083', '#d6c597'][b % 3];
    if (P.season !== 'winter') {
      c = { sown: mix(earth, green, 0.25), growing: green, ripening: mix(green, gold, 0.6), ripe: gold, cut: stubble, fallow: mix(earth, LD.meadow, 0.35) }[P.fieldState] || c;
    }
    if (P.damage === 'drought') c = mix(c, '#b8a27c', 0.6);
    if (P.damage === 'blight') c = mix(c, '#7c6a40', 0.55);
    if (P.damage === 'frost') c = mix(c, '#c9cdc8', 0.45);
    if (P.damage === 'flood' || P.damage === 'long_rain') c = mix(c, '#7b8a92', b % 2 ? 0.7 : 0.35);
    return c;
  }

  /** 筆あと：形の中に、短い線を色をずらして置く。 */
  function brush(g, path, cols, n, w0, w1, r, angle, y0, y1, alpha) {
    g.save();
    g.clip(path);
    g.lineCap = 'round';
    const A = g.canvas.width / g.canvas.height;
    for (let i = 0; i < n; i++) {
      const x = r() * A, y = y0 + r() * (y1 - y0);
      const len = w0 + r() * (w1 - w0), a = angle + (r() - 0.5) * 0.5;
      g.strokeStyle = css(cols[Math.floor(r() * cols.length)], (alpha || 0.45) * (0.4 + r() * 0.6));
      g.lineWidth = len * 0.35;
      g.beginPath(); g.moveTo(x, y); g.lineTo(x + Math.cos(a) * len, y - Math.sin(a) * len); g.stroke();
    }
    g.restore();
  }

  let grain = null;
  function grainTile() {
    if (grain) return grain;
    grain = document.createElement('canvas'); grain.width = grain.height = 160;
    const q = grain.getContext('2d'), img = q.createImageData(160, 160), d = img.data, gr = rng(4242);
    for (let y = 0; y < 160; y++) for (let x = 0; x < 160; x++) {
      const weave = (Math.sin(x * 1.9) * Math.sin(y * 1.9)) * 18;
      const v = 128 + (gr() - 0.5) * 70 + weave;
      const i = (y * 160 + x) * 4; d[i] = d[i + 1] = d[i + 2] = v; d[i + 3] = 255;
    }
    q.putImageData(img, 0, 0);
    return grain;
  }

  /** 一軒：石の一階、木組みの二階、急な屋根。正面に切妻を向けるものと、軒を向けるもの。 */
  function house(g, P, C, x, yb, w, opts) {
    const { tone, LD, r, out, night } = C;
    const d = opts.depth;
    const nth = out.houses.length;
    const which = (ids) => (ids || []).some((h) => (h % 9) + 1 === nth);
    const burnt = which(P.burnt);
    const fresh = which(P.rebuilt);
    const lampFrom = out.lamps.length;
    if (burnt) {
      // 焼け落ちた一軒：黒い梁と崩れた壁だけ
      const hW = w * 0.8;
      g.fillStyle = css(tone('#3a3633', d)); g.fillRect(x - w / 2, yb - hW * 0.45, w, hW * 0.45);
      g.strokeStyle = css(tone('#1d1b1a', d)); g.lineWidth = Math.max(w * 0.05, 0.0008);
      g.beginPath(); g.moveTo(x - w / 2, yb); g.lineTo(x - w / 2, yb - hW); g.moveTo(x + w / 2, yb); g.lineTo(x + w / 2, yb - hW * 0.7);
      g.moveTo(x - w / 2, yb - hW); g.lineTo(x + w * 0.1, yb - hW * 1.3); g.moveTo(x - w * 0.2, yb - hW * 0.6); g.lineTo(x + w * 0.4, yb - hW * 0.95); g.stroke();
      out.houses.push({ x, y: yb, top: yb - hW, w, lamps: [], burnt: true });
      return;
    }
    const walls = ['#a49c8e', '#cfc4ae', '#bfae8a', '#d8d0bf', '#9c968c'];
    const roofs = P.season === 'winter' ? ['#e9edf1', '#dfe5eb'] : ['#4b5261', '#5d5048', '#41474f', '#6a564a'];
    const wall = tone(fresh ? '#d9c29a' : walls[opts.k % walls.length], d), roof = tone(fresh ? '#8a6a48' : roofs[opts.k % roofs.length], d);
    const timber = tone('#5a4636', d);
    const hW = w * (opts.two ? 0.95 : 0.7);
    const gable = opts.k % 3 !== 0;
    // 壁
    g.fillStyle = css(wall); g.fillRect(x - w / 2, yb - hW, w, hW);
    // 二階の木組み
    if (opts.two) {
      g.fillStyle = css(mix(wall, '#efe6d2', 0.3)); g.fillRect(x - w / 2, yb - hW, w, hW * 0.45);
      g.strokeStyle = css(timber, 0.8); g.lineWidth = Math.max(w * 0.035, 0.0006);
      g.beginPath();
      g.moveTo(x - w / 2, yb - hW * 0.55); g.lineTo(x + w / 2, yb - hW * 0.55);
      for (let i = 1; i < 4; i++) { const tx = x - w / 2 + (w * i) / 4; g.moveTo(tx, yb - hW); g.lineTo(tx, yb - hW * 0.55); }
      g.moveTo(x - w / 2, yb - hW * 0.55); g.lineTo(x - w / 4, yb - hW);
      g.moveTo(x + w / 2, yb - hW * 0.55); g.lineTo(x + w / 4, yb - hW);
      g.stroke();
    }
    // 陰の側面
    const side = w * 0.32 * (opts.side || 1);
    g.fillStyle = css(mul(wall, 0.72));
    g.beginPath(); g.moveTo(x + w / 2, yb); g.lineTo(x + w / 2 + side, yb - w * 0.05); g.lineTo(x + w / 2 + side, yb - hW - w * 0.05); g.lineTo(x + w / 2, yb - hW); g.closePath(); g.fill();
    // 屋根
    const rh = w * (gable ? 0.85 : 0.62);
    g.fillStyle = css(roof);
    g.beginPath();
    if (gable) {
      g.moveTo(x - w / 2 - w * 0.06, yb - hW); g.lineTo(x, yb - hW - rh); g.lineTo(x + w / 2 + w * 0.06, yb - hW); g.closePath(); g.fill();
      g.fillStyle = css(mul(roof, 0.75));
      g.beginPath(); g.moveTo(x, yb - hW - rh); g.lineTo(x + side, yb - hW - rh - w * 0.05); g.lineTo(x + w / 2 + side + w * 0.06, yb - hW - w * 0.05); g.lineTo(x + w / 2 + w * 0.06, yb - hW); g.closePath(); g.fill();
    } else {
      g.moveTo(x - w / 2 - w * 0.08, yb - hW); g.lineTo(x - w / 2 + w * 0.12, yb - hW - rh); g.lineTo(x + w / 2 + side - w * 0.05, yb - hW - rh - w * 0.04); g.lineTo(x + w / 2 + side + w * 0.08, yb - hW - w * 0.04); g.closePath(); g.fill();
      g.strokeStyle = css(mul(roof, 1.25), 0.5); g.lineWidth = Math.max(w * 0.02, 0.0005);
      g.beginPath(); g.moveTo(x - w / 2 + w * 0.12, yb - hW - rh); g.lineTo(x + w / 2 + side - w * 0.05, yb - hW - rh - w * 0.04); g.stroke();
    }
    // 煙突
    if (opts.k % 2 === 0) {
      const cx = x + (gable ? w * 0.22 : w * 0.18), ch = rh * 0.55;
      const cyTop = yb - hW - rh * (gable ? 0.55 : 0.92) - ch * 0.4;
      g.fillStyle = css(tone('#7d7468', d)); g.fillRect(cx - w * 0.05, cyTop, w * 0.1, ch);
      out.smokes.push({ x: cx, y: cyTop, s: w * 1.4 });
    }
    // 窓と戸
    const winCol = night || P.time === 'dusk' ? mix(wall, '#1b1a1f', 0.7) : mul(wall, 0.45);
    g.fillStyle = css(winCol);
    const nWin = opts.two ? 2 : 1 + (opts.k % 2);
    for (let i = 0; i < nWin; i++) {
      const wx = x - w / 2 + (w * (i + 1)) / (nWin + 1) - w * 0.06, wy = yb - hW * (opts.two ? 0.35 : 0.62);
      g.fillRect(wx, wy, w * 0.12, w * 0.14);
      if (r() < 0.75) out.lamps.push({ x: wx, y: wy, w: w * 0.12, h: w * 0.14, s: w * 0.9 });
    }
    g.fillStyle = css(mul(timber, 0.8)); g.fillRect(x + w * 0.12, yb - w * 0.32, w * 0.14, w * 0.32);
    if (P.flood) { g.fillStyle = css(mul(wall, 0.7), 0.55); g.fillRect(x - w / 2, yb - hW * 0.28, w, Math.max(w * 0.025, 0.0008)); }
    const lamps = []; for (let i = lampFrom; i < out.lamps.length; i++) lamps.push(i);
    out.houses.push({ x, y: yb, top: yb - hW - rh, w, lamps });
  }

  function tree(g, C, x, yb, hgt, kind, d) {
    const { tone, LD, P, r } = C;
    if (kind === 'pine') {
      const c = tone(C.P.season === 'winter' ? '#2b3a36' : '#2f4636', d);
      g.fillStyle = css(c);
      for (let k = 0; k < 4; k++) {
        const ty = yb - hgt * (0.25 + k * 0.2), tw = hgt * (0.3 - k * 0.06);
        g.beginPath(); g.moveTo(x, ty - hgt * 0.3); g.lineTo(x + tw, ty + hgt * 0.06); g.lineTo(x - tw, ty + hgt * 0.06); g.closePath(); g.fill();
      }
      if (C.P.season === 'winter') {
        g.fillStyle = css(tone('#e9eef3', d), 0.8);
        for (let k = 0; k < 4; k++) { const ty = yb - hgt * (0.25 + k * 0.2), tw = hgt * (0.3 - k * 0.06); g.fillRect(x - tw * 0.6, ty + hgt * 0.02, tw * 1.2, hgt * 0.025); }
      }
    } else {
      const base = C.P.season === 'winter' ? '#5d5650' : C.P.season === 'autumn' ? (r() < 0.5 ? '#b8742f' : '#a2672f') : LD.deciduous;
      const c = tone(base, d);
      g.fillStyle = css(mul(c, 0.6)); g.fillRect(x - hgt * 0.025, yb - hgt * 0.45, hgt * 0.05, hgt * 0.45);
      for (let k = 0; k < 7; k++) {
        const bx = x + (r() - 0.5) * hgt * 0.5, by = yb - hgt * (0.55 + r() * 0.35), br = hgt * (0.16 + r() * 0.12);
        g.fillStyle = css(k < 3 ? mul(c, 0.82) : mix(c, C.SK.rim, 0.08), C.P.season === 'winter' ? 0.5 : 0.95);
        g.beginPath(); g.ellipse(bx, by, br, br * 0.85, 0, 0, Math.PI * 2); g.fill();
      }
      if (C.P.season === 'spring' && r() < 0.6) {
        g.fillStyle = css(tone(LD.bloom || '#efe2e4', d), 0.8);
        for (let k = 0; k < 14; k++) { g.beginPath(); g.arc(x + (r() - 0.5) * hgt * 0.6, yb - hgt * (0.5 + r() * 0.4), hgt * 0.02, 0, Math.PI * 2); g.fill(); }
      }
    }
  }

  function paintVillage(g, P, C) {
    const { vill, rr, r } = C;
    const n = clamp(Math.round(10 + P.households * 0.16), 10, 30) * (P.kind === 'town' ? 1.4 : P.kind === 'hamlet' ? 0.6 : 1);
    const rows = 4;
    const items = [];
    for (let i = 0; i < n; i++) {
      const row = i % rows;
      const t = rr();
      const x = vill.x0 + (vill.x1 - vill.x0) * (0.08 + t * 0.84) * (1 - row * 0.03) + row * 0.02;
      const yb = vill.y0 + row * 0.022 + Math.sin(t * 6) * 0.006 + (x - vill.x0) * 0.025;
      const w = 0.018 + row * 0.0045 + rr() * 0.006;
      items.push({ x, yb, w, row, k: Math.floor(rr() * 12), two: rr() < 0.55, d: 0.42 - row * 0.06 });
    }
    // 木々を間に
    for (let i = 0; i < n * 0.8; i++) {
      const row = Math.floor(rr() * rows), x = vill.x0 + (vill.x1 - vill.x0) * rr();
      items.push({ tree: true, x, yb: vill.y0 + row * 0.022 + 0.004 + (x - vill.x0) * 0.025, hgt: 0.03 + row * 0.008 + rr() * 0.02, kind: rr() < (P.terrain === 'mountain' || P.terrain === 'forest' ? 0.6 : 0.3) ? 'pine' : 'leaf', d: 0.42 - row * 0.06 });
    }
    items.sort((a, b) => a.yb - b.yb);
    for (const it of items) {
      if (it.tree) tree(g, Object.assign({ P }, C), it.x, it.yb, it.hgt, it.kind, it.d);
      else house(g, P, C, it.x, it.yb, it.w, { k: it.k, two: it.two, depth: it.d });
    }
  }

  function paintRoad(g, P, C) {
    const { A, yH, tone, LD, vill, r } = C;
    const roadCol = tone(P.season === 'winter' ? '#d9dde2' : '#a89574', 0.2);
    const sx = 0.22 * A, ex = vill.x0 + 0.05;
    const path = new Path2D();
    const L = (t) => {
      const x = sx + (ex - sx) * t + Math.sin(t * 3.2) * 0.12 * (1 - t);
      const y = 1.02 - (1.02 - (vill.y0 + 0.07)) * Math.pow(t, 0.7);
      const w = 0.16 * Math.pow(1 - t, 1.6) + 0.004;
      return [x, y, w];
    };
    for (let i = 0; i <= 40; i++) { const [x, y, w] = L(i / 40); i ? path.lineTo(x - w, y) : path.moveTo(x - w, y); }
    for (let i = 40; i >= 0; i--) { const [x, y, w] = L(i / 40); path.lineTo(x + w, y); }
    path.closePath();
    g.fillStyle = css(roadCol); g.fill(path);
    brush(g, path, [roadCol.map((v) => v * 0.85), roadCol.map((v) => v * 1.08)], 500 * A, 0.003, 0.012, r, 0.05, yH, 1.05, 0.5);
    // 低い石垣
    g.save();
    for (let i = 0; i < 60; i++) {
      const t = i / 60, [x, y, w] = L(t * 0.85);
      const sz = 0.004 + (1 - t) * 0.012;
      g.fillStyle = css(tone(r() < 0.5 ? '#8f897f' : '#a39d92', 0.2 + t * 0.3));
      g.beginPath(); g.ellipse(x - w - sz * 1.4, y - sz * 0.6, sz * 1.3, sz * 0.75, 0, 0, Math.PI * 2); g.fill();
    }
    g.restore();
  }

  function paintStreet(g, P, C) {
    const { A, yH, tone, LD, r, rr } = C;
    // 通りの地面（石畳）
    const ground = new Path2D(); ground.rect(-0.1, yH + 0.06, A + 0.2, 1);
    const gc = tone(P.season === 'winter' ? '#dfe3e8' : '#9d9384', 0.15);
    g.fillStyle = css(gc); g.fill(ground);
    const vx = A * 0.5, vy = yH + 0.06;
    g.save(); g.clip(ground);
    g.strokeStyle = css(gc.map((v) => v * 0.8), 0.5); g.lineWidth = 0.0015;
    for (let i = 1; i < 26; i++) { const y = vy + Math.pow(i / 26, 2.1) * (1.05 - vy); g.beginPath(); g.moveTo(-0.1, y); g.lineTo(A + 0.1, y); g.stroke(); }
    for (let i = -14; i <= 14; i++) { g.beginPath(); g.moveTo(vx + i * 0.012, vy); g.lineTo(vx + i * 0.22, 1.05); g.stroke(); }
    brush(g, ground, [gc.map((v) => v * 0.86), gc.map((v) => v * 1.1)], 900 * A, 0.003, 0.012, r, 0.05, vy, 1.05, 0.4);
    g.restore();
    // 奥の家並み（小）→ 手前の家並み（大）
    const C2 = Object.assign({ P }, C);
    const rows = [
      { y: vy + 0.008, w: 0.035, n: 16, d: 0.42, spread: 0.55 },
      { y: vy + 0.06, w: 0.07, n: 6, d: 0.25, spread: 0.85 },
      { y: vy + 0.24, w: 0.12, n: 4, d: 0.08, spread: 1.15 },
    ];
    rows.forEach((row, ri) => {
      const items = [];
      for (let i = 0; i < row.n; i++) {
        let side = i % 2 ? 1 : -1;
        let off = (0.1 + (i >> 1) * row.w * 1.25 + rr() * row.w * 0.3);
        if (ri === 0) { side = rr() < 0.5 ? -1 : 1; off = rr() * row.spread * 0.5; }
        const x = vx + side * off * A * 0.6;
        if (ri > 0 && Math.abs(x - vx) < row.w * (ri === 2 ? 4.2 : 1.1)) continue;
        items.push({ x, w: row.w * (0.85 + rr() * 0.3), k: Math.floor(rr() * 12), two: rr() < 0.7, side: -side });
        if (ri > 0 && rr() < 0.5) items.push({ tree: true, x: x + side * row.w * 0.7, hgt: row.w * 2.2 });
      }
      items.sort((a, b) => Math.abs(b.x - vx) - Math.abs(a.x - vx));
      for (const it of items) {
        if (it.tree) tree(g, C2, it.x, row.y, it.hgt, 'leaf', row.d);
        else house(g, P, C, it.x, row.y + (ri ? 0 : rr() * 0.006), it.w, { k: it.k, two: it.two, depth: row.d, side: it.side });
      }
    });
    // 井戸（屋根つき）
    const wx = vx + 0.02, wy = vy + 0.12, ww = 0.05;
    const stone = tone('#8c857a', 0.12), wood = tone('#5a4636', 0.12), roof = tone(P.season === 'winter' ? '#e6ebf0' : '#5b4c42', 0.12);
    g.fillStyle = css(stone); g.beginPath(); g.ellipse(wx, wy, ww * 0.6, ww * 0.16, 0, 0, Math.PI * 2); g.fill();
    g.fillRect(wx - ww * 0.6, wy - ww * 0.45, ww * 1.2, ww * 0.45);
    g.fillStyle = css(mul(stone, 1.15)); g.beginPath(); g.ellipse(wx, wy - ww * 0.45, ww * 0.6, ww * 0.16, 0, 0, Math.PI * 2); g.fill();
    g.fillStyle = css(wood); g.fillRect(wx - ww * 0.55, wy - ww * 1.4, ww * 0.06, ww * 1.0); g.fillRect(wx + ww * 0.49, wy - ww * 1.4, ww * 0.06, ww * 1.0);
    g.fillStyle = css(roof); g.beginPath(); g.moveTo(wx - ww * 0.8, wy - ww * 1.3); g.lineTo(wx, wy - ww * 1.75); g.lineTo(wx + ww * 0.8, wy - ww * 1.3); g.closePath(); g.fill();
  }

  function paintForeground(g, P, C) {
    const { A, yH, tone, LD, r, night } = C;
    const shot = P.shot;
    const fg = tone(P.season === 'winter' ? '#d3d9e0' : mix(LD.meadow, '#2f3a26', 0.45), 0);
    // 下の縁の草むら
    const bank = new Path2D();
    bank.moveTo(-0.1, 1.1);
    for (let i = 0; i <= 50; i++) {
      const x = -0.1 + (i / 50) * (A + 0.2);
      const y = 0.93 + Math.sin(x * 4.1) * 0.02 + Math.sin(x * 11) * 0.008 + (shot === 'street' || shot === 'threshold' ? 0.05 : 0);
      bank.lineTo(x, y);
    }
    bank.lineTo(A + 0.1, 1.1); bank.closePath();
    g.fillStyle = css(mul(fg, 0.85)); g.fill(bank);
    brush(g, bank, [mul(fg, 0.7), mul(fg, 1.05), mix(fg, C.SK.rim, 0.1)], 900 * A, 0.006, 0.03, r, Math.PI / 2, 0.88, 1.05, 0.55);
    if (P.season !== 'winter' && shot !== 'street' && shot !== 'threshold') {
      // 野の花
      const fl = P.season === 'spring' ? ['#f3eee6', '#e7c9d6'] : P.season === 'summer' ? ['#d8463a', '#6e7fc4', '#f2ead8'] : ['#d9b36a'];
      for (let i = 0; i < 90 * A; i++) {
        g.fillStyle = css(tone(fl[i % fl.length], 0), night ? 0.25 : 0.8);
        g.beginPath(); g.arc(r() * A, 0.9 + r() * 0.1, 0.0015 + r() * 0.002, 0, Math.PI * 2); g.fill();
      }
    }
    if (shot === 'night_outside' || shot === 'approach') {
      // 手前のひともとの松
      const x = shot === 'night_outside' ? 0.12 * A : 0.04 * A;
      if (shot === 'night_outside' || P.terrain === 'mountain' || P.terrain === 'forest') {
        tree(g, Object.assign({ P }, C), x, 1.0, shot === 'night_outside' ? 0.62 : 0.5, 'pine', 0);
      }
    }
    if (shot === 'graveyard') {
      const st = tone(P.season === 'winter' ? '#c9ced5' : '#8d887e', 0.05);
      for (let i = 0; i < 9; i++) {
        const x = A * (0.5 + i * 0.055) + r() * 0.02, y = 0.86 + (i % 3) * 0.035, hh = 0.07 + r() * 0.04, ww = hh * 0.42;
        g.fillStyle = css(mul(st, 0.85 + r() * 0.2));
        g.beginPath(); g.moveTo(x - ww / 2, y); g.lineTo(x - ww / 2, y - hh + ww * 0.3); g.quadraticCurveTo(x, y - hh - ww * 0.2, x + ww / 2, y - hh + ww * 0.3); g.lineTo(x + ww / 2, y); g.closePath(); g.fill();
        g.fillStyle = css(mul(st, 0.6)); g.fillRect(x + ww / 2, y - hh + ww * 0.3, ww * 0.12, hh - ww * 0.3);
      }
      // この一年に葬られた人の数だけ、新しい土饅頭（カーネルの scene.marks の grave）
      const earth = tone('#6b5a45', 0.05);
      for (let i = 0; i < Math.min(P.graves || 0, 8); i++) {
        const x = A * (0.18 + i * 0.045), y = 0.9 + (i % 2) * 0.03;
        g.fillStyle = css(earth); g.beginPath(); g.ellipse(x, y, 0.022, 0.009, 0, Math.PI, 0); g.fill();
        g.strokeStyle = css(tone('#5a4636', 0.05)); g.lineWidth = 0.003;
        g.beginPath(); g.moveTo(x, y - 0.006); g.lineTo(x, y - 0.05); g.moveTo(x - 0.012, y - 0.036); g.lineTo(x + 0.012, y - 0.036); g.stroke();
      }
      g.fillStyle = css(mul(st, 0.75));
      for (let i = 0; i < 40; i++) { g.beginPath(); g.ellipse(A * 0.45 + i * 0.016, 0.94 + Math.sin(i) * 0.004, 0.012, 0.007, 0, 0, Math.PI * 2); g.fill(); }
    }
    if (shot === 'shrine') {
      const st = tone('#8a857b', 0.04), x = A * 0.8, y = 0.93;
      tree(g, Object.assign({ P }, C), A * 0.86, 1.0, 0.75, 'leaf', 0);
      g.fillStyle = css(st); g.fillRect(x - 0.05, y - 0.16, 0.1, 0.16);
      g.fillStyle = css(mul(st, 0.45)); g.beginPath(); g.moveTo(x - 0.03, y - 0.04); g.lineTo(x - 0.03, y - 0.11); g.quadraticCurveTo(x, y - 0.14, x + 0.03, y - 0.11); g.lineTo(x + 0.03, y - 0.04); g.closePath(); g.fill();
      g.fillStyle = css(mul(st, 1.15)); g.beginPath(); g.moveTo(x - 0.065, y - 0.16); g.lineTo(x, y - 0.2); g.lineTo(x + 0.065, y - 0.16); g.closePath(); g.fill();
    }
  }

  return { paint };
})();

// ════════════════════════════════════════════════════════════════════ 絵：舞台

const Stage = {
  key: null,
  info: { lamps: [], smokes: [], houses: [] },
  want: null,
  fx: [],
};

async function showPicture(opts) {
  const want = wantPicture();
  if (opts && opts.override) Object.assign(want, opts.override);
  const W = Math.round(window.innerWidth * (window.devicePixelRatio || 1));
  const H = Math.round(window.innerHeight * (window.devicePixelRatio || 1));
  const art = pickArt(want);
  const key = JSON.stringify([want.set, want.shot, want.season, want.time, want.weather, want.overcast, want.fieldState, want.damage, want.burnt, want.rebuilt, want.flood, want.graves, want.terrain, want.seed, art && art.name, W, H]);
  Stage.want = want;
  document.documentElement.dataset.time = want.time;
  document.documentElement.dataset.season = want.season;
  $('#stage').classList.toggle('focus', !!G.talking);
  if (key === Stage.key) { if (G.scene && !(opts && opts.override)) renderFigures(); return; }
  Stage.key = key;
  let layer;
  if (art) {
    layer = h('div', { class: 'layer art' });
    const img = new Image();
    img.decoding = 'async';
    img.alt = '';
    img.src = ART_ROOT + want.set + '/' + art.name + ART_EXT;
    try { await img.decode(); } catch (e) { /* 一覧にあるのに読めないときは、仮の風景へ */ img.remove(); return paintLayer(want, W, H, key, opts); }
    layer.append(img);
    // 欲しい時刻と絵の時刻が違うとき、色で寄せる
    const shift = TIMES.indexOf(want.time) - TIMES.indexOf(art.time);
    if (shift) layer.dataset.shift = want.time;
    const anc = ANCHORS[art.name] || {};
    Stage.info = { lamps: anc.lamps || [], smokes: anc.smokes || [], houses: anc.houses || [] };
    return mountLayer(layer, opts);
  }
  return paintLayer(want, W, H, key, opts);
}

function paintLayer(want, W, H, key, opts) {
  const cv = h('canvas', { class: 'layer' });
  cv.width = W; cv.height = H;
  const shot = want.shot === 'threshold' ? 'street' : want.shot;
  const info = Painter.paint(cv, Object.assign({}, want, { shot }));
  Stage.info = info;
  if (G.scene && !(opts && opts.override)) renderFigures();
  return mountLayer(cv, opts);
}

function mountLayer(layer, opts) {
  const pic = $('#pic');
  layer.style.transitionDuration = (opts && opts.slow ? 2600 : 1100) + 'ms';
  pic.append(layer);
  void layer.offsetWidth;
  layer.classList.add('in');
  const olds = Array.from(pic.children).filter((c) => c !== layer);
  setTimeout(() => olds.forEach((o) => o.remove()), (opts && opts.slow ? 2700 : 1200));
}

/** どの窓に灯がともっているか（FX の灯りと、夜に戸口を訪ねる人の置き場所で同じ答えを使う）。 */
const lampLit = (i, time) => (i * 7) % 10 <= (time === 'night' ? 4 : 6);

// ── 動く重ね絵（paint.js の雨・雪・蛍・灯り・煙を、この画面の絵に合わせて移したもの）
const FX = {
  cv: null, g: null, t0: performance.now(), last: 0, running: false,
  size() {
    const dpr = window.devicePixelRatio || 1;
    this.cv.width = Math.round(innerWidth * dpr); this.cv.height = Math.round(innerHeight * dpr);
  },
  start() {
    this.cv = $('#fx'); this.g = this.cv.getContext('2d'); this.size();
    if (this.running) return;
    this.running = true;
    const loop = (now) => {
      if (!this.running) return;
      requestAnimationFrame(loop);
      if (document.hidden || now - this.last < 33) return;
      this.last = now;
      try { this.draw((now - this.t0) / 1000); } catch (e) { if (!this.warned) { this.warned = true; console.debug('fx', e); } }
    };
    requestAnimationFrame(loop);
  },
  draw(t) {
    const g = this.g, W = this.cv.width, H = this.cv.height, A = W / H;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, W, H);
    const w = Stage.want;
    if (!w) return;
    g.setTransform(H, 0, 0, H, 0, 0);
    const time = w.time, dark = time === 'night' ? 1 : time === 'dusk' ? 0.65 : 0;
    // 煙：ほどけていく小さな塊
    if (w.smoke && Stage.info.smokes.length) {
      const col = time === 'night' ? '120,130,150' : '218,214,206';
      for (const [i, m] of Stage.info.smokes.entries()) {
        if (i % 2) continue;
        const x0 = m.x * A, y0 = m.y, sz = m.s;
        for (let k = 0; k < 9; k++) {
          const u = ((t * 0.07 + k / 9 + i * 0.13) % 1);
          const x = x0 + u * u * sz * 1.6 + Math.sin(u * 4 + i) * sz * 0.1, y = y0 - u * sz * 3.2;
          const rad = sz * (0.12 + u * 0.55);
          const a = 0.16 * (1 - u) * Math.min(1, u * 6);
          const rg = g.createRadialGradient(x, y, 0, x, y, rad);
          rg.addColorStop(0, `rgba(${col},${a})`); rg.addColorStop(1, `rgba(${col},0)`);
          g.fillStyle = rg; g.beginPath(); g.arc(x, y, rad, 0, Math.PI * 2); g.fill();
        }
      }
    }
    // 灯り
    if (dark > 0 && Stage.info.lamps.length) {
      for (const [i, l] of Stage.info.lamps.entries()) {
        if (!lampLit(i, time)) continue;
        const f = 0.85 + 0.15 * Math.sin(t * 2.3 + i) * Math.sin(t * 1.3 + i * 2);
        const cx = (l.x + l.w / 2) * A, cy = l.y + l.h / 2;
        const R = Math.max(l.s * 0.7, 0.006);
        const rg = g.createRadialGradient(cx, cy, 0, cx, cy, R);
        rg.addColorStop(0, `rgba(255,196,120,${0.32 * dark * f})`); rg.addColorStop(1, 'rgba(255,196,120,0)');
        g.fillStyle = rg; g.beginPath(); g.arc(cx, cy, R, 0, Math.PI * 2); g.fill();
        g.fillStyle = `rgba(255,214,150,${0.9 * dark * f})`;
        g.fillRect(l.x * A, l.y, Math.max(l.w * A, 0.0012), Math.max(l.h, 0.0012));
      }
    }
    // 雨・雪
    if (w.falling === 'rain') {
      const n = Math.round(420 * A);
      g.strokeStyle = time === 'night' ? 'rgba(200,210,230,0.28)' : 'rgba(70,80,92,0.32)'; g.lineWidth = 0.0009;
      g.beginPath();
      let sd = 11;
      const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
      for (let i = 0; i < n; i++) {
        const L = 0.05 + rnd() * 0.08, sp = 1.6 + rnd() * 0.8;
        const y = ((rnd() + t * sp) % 1.2) - 0.1, x = ((rnd() * (A + 0.4) + 0.16 * t * sp) % (A + 0.4)) - 0.2;
        const sl = w.wind === 'strong' ? 0.4 : w.wind === 'breeze' ? 0.16 : 0.05;
        g.moveTo(x, y); g.lineTo(x + sl * L, y + L);
      }
      g.stroke();
    } else if (w.falling === 'hail') {
      let sd = 31;
      const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
      // 雹：重く、まっすぐ速く落ちる白い粒（雪のように漂わない）
      g.strokeStyle = time === 'night' ? 'rgba(220,228,240,0.5)' : 'rgba(245,247,250,0.75)';
      g.lineCap = 'round';
      for (let j = 0; j < 60 * A; j++) {
        const sp = 2.4 + rnd() * 1.2, yy = ((rnd() + t * sp) % 1.1) - 0.05, xx = rnd() * A, L = 0.003 + rnd() * 0.004;
        g.lineWidth = 0.0026 + rnd() * 0.0016;
        g.beginPath(); g.moveTo(xx, yy); g.lineTo(xx + L * 0.05, yy + L); g.stroke();
      }
    } else if (w.falling === 'snow') {
      let sd = 23;
      const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
      g.fillStyle = time === 'night' ? 'rgba(221,228,242,0.85)' : 'rgba(251,248,242,0.9)';
      for (let j = 0; j < 320 * A; j++) {
        const rr = Math.pow(rnd(), 2.2) * 0.005 + 0.0011, fs = 0.04 + rr * 10;
        const yy = ((rnd() + t * fs) % 1.05) - 0.02, xx = (((rnd() * A + Math.sin(t * 0.7 + j) * 0.01 + 0.01 * t) % A) + A) % A;
        g.beginPath(); g.arc(xx, yy, rr, 0, Math.PI * 2); g.fill();
      }
    }
    // 蛍
    if (w.fireflies) {
      let sd = 5;
      const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
      for (let i = 0; i < 46; i++) {
        const bx = rnd() * A, by = 0.6 + Math.pow(rnd(), 0.7) * 0.38, ph = rnd() * 10;
        const x = bx + Math.sin(t * 0.45 + ph) * 0.012, y = by + Math.sin(t * 0.33 + ph * 1.3) * 0.008;
        const on = Math.max(0, Math.sin(t * 1.6 + ph * 3));
        const r = 0.0014 + 0.002 * (y - 0.6) / 0.4;
        g.fillStyle = `rgba(233,247,143,${0.16 * on})`; g.beginPath(); g.arc(x, y, r * 4, 0, Math.PI * 2); g.fill();
        g.fillStyle = `rgba(246,255,196,${on})`; g.beginPath(); g.arc(x, y, r, 0, Math.PI * 2); g.fill();
      }
    }
    // 術の光
    Stage.fx = Stage.fx.filter((e) => t - e.t0 < e.dur);
    for (const e of Stage.fx) drawSpell(g, A, e, t - e.t0);
  },
};

const Q_COLOR = {
  water: [130, 190, 225], fire: [255, 140, 70], warmth: [255, 196, 120], growth: [200, 232, 130], life: [255, 226, 214],
  fever: [176, 150, 205], matter: [205, 210, 220], memory: [190, 176, 232], feeling: [240, 170, 190], ground: [200, 160, 110],
  mana: [180, 235, 245], star: [235, 230, 255], time: [232, 214, 160],
};
function spell(quantity, outcome, scope) {
  const t0 = (performance.now() - FX.t0) / 1000;
  Stage.fx.push({ t0, dur: 4.2, col: Q_COLOR[quantity] || [230, 230, 230], outcome, wide: scope === 'place' || scope === 'region', x: scope === 'place' || scope === 'region' ? 0.62 : 0.66, y: scope === 'place' || scope === 'region' ? 0.62 : 0.74 });
}
function drawSpell(g, A, e, dt) {
  const [r, gg, b] = e.col;
  const cx = e.x * A, cy = e.y;
  const u = dt / e.dur;
  const fade = u < 0.15 ? u / 0.15 : 1 - (u - 0.15) / 0.85;
  if (e.outcome === 'nothing') {
    g.strokeStyle = `rgba(${r},${gg},${b},${0.25 * fade * (1 - u)})`; g.lineWidth = 0.002;
    g.beginPath(); g.arc(cx, cy, 0.02 + u * 0.02, 0, Math.PI * 2); g.stroke();
    return;
  }
  if (e.outcome === 'dispersed' || e.outcome === 'spilled') {
    let sd = 77;
    const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
    for (let i = 0; i < 90; i++) {
      const a = rnd() * Math.PI * 2, sp = 0.05 + rnd() * 0.25;
      const drift = e.outcome === 'spilled' ? u * 0.3 : 0;
      const x = cx + Math.cos(a) * sp * u + drift, y = cy + Math.sin(a) * sp * u * 0.5 - u * 0.05;
      g.fillStyle = `rgba(${r},${gg},${b},${0.6 * fade * rnd()})`;
      g.beginPath(); g.arc(x, y, 0.002 + rnd() * 0.003, 0, Math.PI * 2); g.fill();
    }
    return;
  }
  if (e.outcome === 'rebound') {
    const tx = A * 0.25, ty = 1.0;
    const k = Math.min(1, u * 2);
    const x = cx + (tx - cx) * k, y = cy + (ty - cy) * k;
    const rg = g.createRadialGradient(x, y, 0, x, y, 0.12);
    rg.addColorStop(0, `rgba(${r},${gg},${b},${0.55 * fade})`); rg.addColorStop(1, `rgba(${r},${gg},${b},0)`);
    g.fillStyle = rg; g.beginPath(); g.arc(x, y, 0.12, 0, Math.PI * 2); g.fill();
    return;
  }
  const broken = e.outcome === 'faltered' || e.outcome === 'collapsed';
  const R = (e.wide ? 0.9 : 0.25) * Math.pow(u, 0.6);
  g.save(); g.translate(cx, cy); g.scale(1, 0.45);
  const rg = g.createRadialGradient(0, 0, 0, 0, 0, Math.max(R, 0.01));
  rg.addColorStop(0, `rgba(${r},${gg},${b},${0.0})`);
  rg.addColorStop(0.75, `rgba(${r},${gg},${b},${(broken ? 0.08 : 0.13) * fade})`);
  rg.addColorStop(1, `rgba(${r},${gg},${b},0)`);
  g.fillStyle = rg; g.beginPath(); g.arc(0, 0, Math.max(R, 0.01), 0, Math.PI * 2); g.fill();
  g.restore();
  g.strokeStyle = `rgba(${r},${gg},${b},${(broken ? 0.4 : 0.16) * fade * (1 - u)})`; g.lineWidth = 0.0012;
  g.beginPath();
  if (broken) {
    for (let i = 0; i < 9; i++) { const a0 = (i / 9) * Math.PI * 2 + u, a1 = a0 + 0.35 * (1 - u); g.moveTo(cx + Math.cos(a0) * R, cy + Math.sin(a0) * R * 0.45); g.ellipse(cx, cy, Math.max(R, 0.01), Math.max(R * 0.45, 0.005), 0, a0, a1); }
  } else g.ellipse(cx, cy, Math.max(R, 0.01), Math.max(R * 0.45, 0.005), 0, 0, Math.PI * 2);
  g.stroke();
  if (!broken) { // 立ちのぼる粒
    let sd = 31;
    const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
    for (let i = 0; i < (e.wide ? 140 : 50); i++) {
      const a = rnd() * Math.PI * 2, rad = rnd() * (e.wide ? 0.8 : 0.2);
      const x = cx + Math.cos(a) * rad, y = cy + Math.sin(a) * rad * 0.45 - u * (0.05 + rnd() * 0.12);
      g.fillStyle = `rgba(${r},${gg},${b},${0.7 * fade * rnd()})`;
      g.beginPath(); g.arc(x, y, 0.0012 + rnd() * 0.002, 0, Math.PI * 2); g.fill();
    }
  }
}

// ════════════════════════════════════════════════════════════════════ 読むところ

/** 新しいひと区切りを読みものに足す。前のものは少し退く。 */
function passage(kids, cls) {
  const read = $('#read');
  for (const p of read.querySelectorAll('.passage:not(.past)')) p.classList.add('past');
  // 古すぎるものは落とす（読みものの長さを保つ）
  const all = read.querySelectorAll('.passage');
  for (let i = 0; i < all.length - 14; i++) all[i].remove();
  const el = h('section', { class: 'passage' + (cls ? ' ' + cls : '') }, kids);
  read.append(el);
  requestAnimationFrame(() => {
    el.classList.add('in');
    const top = el.offsetTop - read.offsetTop - 8;
    read.scrollTo({ top, behavior: 'smooth' });
  });
  return el;
}
const para = (text, cls) => h('p', { class: cls || null }, text);

function renderWhere() {
  const sp = spot(here());
  $('#realm').textContent = realmOf(sp);
  $('#place').textContent = G.scene.name;
  $('#when').textContent = `${G.sum.date}　${SLOT_WORD[G.scene.slot] || ''}`;
  renderSense();
}

/** 身の内と土地の気：言葉はカーネルのまま。横に、あなたの姿と土地の姿を描き、満ち具合を光の高さで見せる。 */
const SENSE_SHAPE = {
  self: 'M10 11.5 C6.2 12.4 5.2 19 4.4 39 L15.6 39 C14.8 19 13.8 12.4 10 11.5 Z M10 2.7 A3.9 3.9 0 1 1 9.99 2.7 Z',
  land: 'M0 39 C4 30 7 24 11 22 C14 20.5 16 24 19 27 C23 23 27 21 31 24 C34 27 37 33 40 39 Z',
};
function senseRow(kind, words, level) {
  const box = kind === 'self' ? '0 0 20 40' : '0 0 40 40';
  const id = 'sense-clip-' + kind;
  const lv = Math.max(0, Math.min(1, level));
  let row = $('#sense .' + kind);
  if (!row) {
    row = h('div', { class: 'sense-row ' + kind },
      s('svg', { class: 'vessel', viewBox: box, 'aria-hidden': 'true' },
        s('defs', null, s('clipPath', { id }, s('path', { d: SENSE_SHAPE[kind] }))),
        s('g', { 'clip-path': `url(#${id})` }, s('rect', { class: 'fill', x: 0, y: 0, width: 40, height: 40 })),
        s('path', { class: 'edge', d: SENSE_SHAPE[kind] })),
      h('span', { class: 'words' }));
    $('#sense').append(row);
  }
  const prev = Number(row.dataset.level || lv);
  row.dataset.level = String(lv);
  row.querySelector('.fill').style.transform = `translateY(${((1 - lv) * 40).toFixed(2)}px)`;
  row.querySelector('.words').textContent = words;
  if (lv < prev) flashSense(kind);
}
function flashSense(kind) {
  const row = $('#sense .' + kind);
  if (!row) return;
  row.classList.remove('drawn'); void row.offsetWidth; row.classList.add('drawn');
}
function renderSense() {
  const m = (G.magic && G.magic.mana) || {};
  senseRow('self', G.scene.self || m.self_words || '', m.max ? m.self / m.max : 1);
  senseRow('land', G.scene.land || m.land_words || '', m.land_base ? m.land / m.land_base : 1);
}

/** カーネルの scene を、数行の地の文にする。 */
function sceneProse(sc, opts) {
  const out = [];
  if (opts && opts.lead) out.push(para(opts.lead, 'lead'));
  out.push(para(sc.sky));
  const feel = sc.feel;
  out.push(para(feel));
  if (sc.remembrance) out.push(para(sc.remembrance));
  const today = (sc.today || []).filter((x) => x.kind !== 'recognized').slice(0, 2).map((x) => x.text);
  const weather = (sc.ongoing || []).find((x) => x.kind === 'weather');
  if (weather && !today.some((t) => t.includes('雹') && weather.text.includes('雹'))) today.push(weather.text);
  if (today.length) out.push(para(today.join('')));
  const rec = (sc.today || []).filter((x) => x.kind === 'recognized').map((x) => x.text);
  if (rec.length) out.push(para(rec.slice(0, 2).join(''), 'about-you'));
  if (sc.heard && sc.heard.length) out.push(para(sc.heard[0].text, 'heard'));
  const mages = sc.mages || [];
  const bits = [];
  if (mages.length) bits.push(`ここで術を使うのは、${mages.slice(0, 3).map((m) => `${m.role}の${given(m.name)}`).join('と、')}。`);
  if (sc.shrine) bits.push(`${sc.shrine}が祀られている。`);
  if (bits.length) out.push(para(bits.join(''), 'quiet'));
  return out;
}

/** 「あたりを見てまわる」：続いていること、近ごろのこと。 */
async function lookAround() {
  leaveTalk();
  const sc = G.scene;
  const kids = [h('p', { class: 'kicker', text: 'あたりを見てまわる' })];
  // 土地に残る跡（カーネルの scene.marks）
  const mk = (sc.marks || []).filter((m) => m.kind !== 'grave').map((m) => m.text);
  if (mk.length) kids.push(para(mk.slice(0, 3).join('')));
  // 宮廷のことで、いま分かっていること（戸口に来ていないもの）
  for (const c of G.courts || []) if (!envoys().some((e) => e.realm === c.realm)) for (const l of c.lines || []) kids.push(para(l, 'quiet'));
  for (const x of (sc.ongoing || []).filter((x) => x.kind !== 'weather').slice(0, 3)) kids.push(para(x.text));
  for (const x of (sc.recent || []).slice(0, 2)) kids.push(para(undate(x.text)));
  if ((sc.heard || []).length > 1) for (const x of sc.heard.slice(1, 3)) kids.push(para(x.text, 'heard'));
  for (const x of (sc.upcoming || []).slice(0, 2)) kids.push(para(x.text, 'quiet'));
  // ここで術を使う人と、その人の知っている術（カーネルの mages）
  try {
    const m = await ask({ cmd: 'mages' });
    const rows = (m.practitioners || []).slice(0, 6).map((x) => h('p', { class: 'craft' },
      h('span', { class: 'craft-who', text: `${x.role}の${given(x.name)}` }),
      h('span', { class: 'craft-age', text: `${kan(x.age)}歳${x.folk && x.folk !== '人' ? '・' + x.folk : ''}` }),
      x.workings && x.workings.length ? h('span', { class: 'craft-knows', text: x.workings.join('、') }) : null));
    if (rows.length) kids.push(h('p', { class: 'kicker', text: 'ここで術を使う人' }), ...rows);
  } catch (e) { /* 術者がいなければ、それでよい */ }
  if (sc.year_line) kids.push(para(sc.year_line, 'quiet'));
  if (kids.length > 1) passage(kids);
}

// ── 見えている人々：絵の地面に立たせる
/** 見えている人：向こうから来る人、宮廷の使い、名の知れた人、身内。居場所はカーネルの scene.whereabouts。 */
function figurePeople() {
  const sc = G.scene;
  const at = new Map((sc.whereabouts || []).map((x) => [x.id, x.at]));
  const seen = new Map();
  for (const c of envoys()) seen.set('court:' + c.realm, c);
  for (const a of sc.approach || []) {
    const p = (sc.people || []).find((x) => x.id === a.person);
    seen.set(a.person, { id: a.person, name: a.name, label: labelFor(a.person, a.name), line: p ? p.line : null, approach: a.scene, at: 'near' });
  }
  for (const k of (G.sum.player.kin || [])) {
    if (!k.alive || k.home !== here() || seen.has(k.id)) continue;
    G.labels[k.id] = `${k.role}の${given(k.name)}`;
    seen.set(k.id, { id: k.id, name: k.name, label: G.labels[k.id], line: null, at: at.get(k.id) || 'home', kin: true });
  }
  for (const p of sc.people || []) {
    if (!seen.has(p.id)) seen.set(p.id, { id: p.id, name: p.name, label: p.label, line: p.line, at: at.get(p.id) || 'home' });
  }
  return Array.from(seen.values()).filter((p) => p.at !== 'away');
}

/** 戸口に立つ宮廷・組合の使い（カーネルの court。返事を待っているもの）。謁見は、宮廷のある町でだけ。 */
function envoys() {
  const out = [];
  for (const c of G.courts || []) {
    if (!(c.answer_texts || []).length || c.awaiting === 'none') continue;
    const realm = (G.map.realms || []).find((r) => r.id === c.realm);
    const away = c.awaiting === 'audience' && !(realm && realm.capital === here());
    if (away) continue;
    const label = c.awaiting === 'guild' ? '町の組合の使い' : c.awaiting === 'audience' ? `${c.name}の宮廷` : c.awaiting === 'summons' ? `${c.name}の使い` : `${c.name}の宮廷の使い`;
    out.push({ court: c, realm: c.realm, label, line: null, approach: 'court', at: 'near' });
  }
  return out;
}

function renderFigures() {
  document.body.classList.toggle('talking', !!G.talking);
  const box = $('#figures');
  const quiet = Stage.want && (Stage.want.shot === 'graveyard' || Stage.want.shot === 'shrine');
  if (quiet || G.talking || !G.scene || document.body.classList.contains('veiled')) { box.replaceChildren(); G.figKey = null; return; }
  const ppl = figurePeople();
  const time = Stage.want ? Stage.want.time : 'day';
  const dark = time === 'night' || time === 'dusk';
  const info = Stage.info || {};
  const houses = (info.houses || []).filter((o) => !o.burnt && o.x > 0.44 && o.x < 0.97 && o.y < 0.93);
  const spread = (list, n, dx, taken) => {
    const out = [];
    for (const o of list.slice().sort((a, b) => b.w - a.w)) {
      if (out.length >= n) break;
      if ([...out, ...taken].every((q) => Math.abs(q.x - o.x) > dx || Math.abs(q.y - o.y) > 0.07)) out.push(o);
    }
    return out;
  };
  const SLOTS = {
    near: [[0.6, 0.84], [0.76, 0.88], [0.88, 0.82]],
    field: [[0.56, 0.71], [0.8, 0.69], [0.68, 0.77], [0.92, 0.74], [0.62, 0.64], [0.86, 0.63]],
    edge: [[0.95, 0.6], [0.5, 0.63], [0.97, 0.7]],
  };
  const used = { near: 0, field: 0, edge: 0 };
  const place = [];
  const take = (kind) => { const l = SLOTS[kind]; const xy = l[used[kind]++ % l.length]; return { x: xy[0], y: xy[1] }; };
  const group = (p) => p.at === 'near' ? 'near'
    : ['field', 'pasture'].includes(p.at) ? 'field'
    : ['forest', 'shore'].includes(p.at) ? 'edge'
    : ['home', 'bed', 'lodging'].includes(p.at) ? 'door' : 'village';
  const doors = [], village = [];
  for (const p of ppl) {
    const gk = group(p);
    if (gk === 'door') doors.push(p);
    else if (gk === 'village') village.push(p);
    else if (place.length < 8) place.push({ p, ...take(gk), kind: 'out' });
  }
  const atEdge = spread(houses, village.length, 0.1, []);
  village.forEach((p, i) => { const o = atEdge[i]; if (o) place.push({ p, x: o.x + o.w * 0.4, y: o.y + 0.03, kind: 'out' }); else place.push({ p, ...take('field'), kind: 'out' }); });
  // 家の中の人：戸口から訪ねる。暗くなれば灯のともる家に
  const homes = dark ? houses.filter((o) => o.lamps.some((k) => lampLit(k, time))) : houses;
  const at = spread(homes, Math.min(doors.length, 4), 0.09, atEdge);
  doors.slice(0, at.length).forEach((p, i) => place.push({ p, x: at[i].x, y: at[i].top - 0.004, kind: 'door' }));
  const key = JSON.stringify(place.map((q) => [q.p.id || q.p.label, q.x.toFixed(3), q.y.toFixed(3), q.kind]));
  if (key === G.figKey) return;
  G.figKey = key;
  box.replaceChildren();
  const firstCaller = ((G.scene.approach || [])[0] || {}).person;
  place.forEach(({ p, x, y, kind }, i) => {
    const near = !!p.approach;
    const door = kind === 'door';
    const go = p.court ? () => meetCourt(p.court, p.label) : () => talkTo(p.id);
    // 奥にいる人ほど小さく
    const size = Math.round(Math.max(15, Math.min(34, 15 + (y - 0.58) * 72)));
    box.append(h('button', {
      type: 'button', class: 'figure' + (near ? ' near' : '') + (door ? ' door' : '') + (p.court ? ' envoy' : ''),
      'data-id': p.id === undefined ? '' : String(p.id),
      style: `left:${(x * 100).toFixed(1)}%;top:${(y * 100).toFixed(1)}%;--d:${(i * 0.18).toFixed(2)}s;--s:${size}px;--sway:${(((i * 7) % 5) * 0.37).toFixed(2)}s`,
      'aria-label': door ? `${p.label}の家の戸を叩く` : `${p.label}に話しかける`,
      onclick: go,
    },
    door ? null : personShape(p.court ? 'envoy' : 'folk'),
    near && !door && p.id === firstCaller ? h('span', { class: 'calling', 'aria-hidden': 'true', text: '「……」' }) : null,
    h('span', { class: 'who', text: p.label }),
    door ? h('span', { class: 'doing', text: p.at === 'bed' ? '床に就いている' : '戸を叩く' }) : p.line ? h('span', { class: 'doing', text: p.line }) : null));
  });
  watchPointer();
}

/** 人の姿：頭と、外套の裾。小さく描く（灯りの縁取りで、暗がりでも見える）。 */
function personShape(kind) {
  const body = kind === 'envoy'
    ? 'M10 11.5 C6 12.5 5 19 3.6 39 L16.4 39 C15 19 14 12.5 10 11.5 Z'
    : 'M10 11.5 C6.2 12.4 5.2 19 4.4 39 L15.6 39 C14.8 19 13.8 12.4 10 11.5 Z';
  return s('svg', { class: 'body', viewBox: '0 0 20 40', 'aria-hidden': 'true' },
    s('ellipse', { class: 'glow', cx: 10, cy: 38.5, rx: 9, ry: 1.6 }),
    s('path', { class: 'cloak', d: body }),
    kind === 'envoy' ? s('path', { class: 'staff', d: 'M17.5 6 L17.5 39' }) : null,
    s('circle', { class: 'head', cx: 10, cy: 6.6, r: 3.9 }));
}

/** 指が近づくと、その人がこちらに気づく。 */
let pointerBound = false;
function watchPointer() {
  if (pointerBound) return;
  pointerBound = true;
  let raf = 0, px = -1e4, py = -1e4;
  const look = () => {
    raf = 0;
    for (const f of document.querySelectorAll('#figures .figure')) {
      const r = f.getBoundingClientRect();
      const d = Math.hypot(px - (r.left + r.width / 2), py - (r.top + r.height * 0.6));
      f.classList.toggle('aware', d < 150);
    }
  };
  document.addEventListener('pointermove', (e) => { px = e.clientX; py = e.clientY; if (!raf) raf = requestAnimationFrame(look); }, { passive: true });
}

// ── 手（すること）
/** 話のあとで頭に浮かんだ術：その形のまま、編みにかかれる。 */
function thoughtEl(cls) {
  const t = G.thought;
  if (!t) return null;
  return h('button', {
    type: 'button', class: 'thought-next ' + (cls || ''), 'data-verb': 'thought',
    onclick: guard(() => openLoom({ working: t.working, target: t.target, origin: t.origin, first: true })),
  },
  cls === 'in-hands' ? null : h('span', { class: 'thought-words', text: `「${t.words}」` }),
  h('span', { class: 'thought-act', text: cls === 'in-hands' ? '頭に浮かんだ形で、術を編む' : 'この形で、術を編んでみる' }));
}
function renderVerbs() {
  const v = $('#verbs');
  const sc = G.scene;
  if (G.thought && G.thought.place !== here()) G.thought = null;
  const kind = KIND_WORD[(spot(here()) || {}).kind] || '村';
  const main = [
    ['loom', '術を編む', () => G.thought ? openLoom({ working: G.thought.working, target: G.thought.target, origin: G.thought.origin }) : openLoom()],
    ['time', '時を過ごす', () => openTime()],
    ['road', `${kind}を発つ`, () => openMap()],
  ];
  const minor = [
    ['look', 'あたりを見てまわる', () => { setShot('street'); lookAround(); }],
    (sc.attempts || []).some((a) => a.trail) ? ['trace', '跡をたどる', () => followTrail()] : null,
    ['graves', '墓地を歩く', () => walkGraves()],
    sc.shrine ? ['pray', '祠へ行く', () => openPray()] : null,
    ['notes', '覚え書きをめくる', () => openNotebook()],
  ].filter(Boolean);
  const leave = G.sum.player.unravel;
  v.replaceChildren(...[
    leave && !G.thought ? h('button', {
      type: 'button', class: 'thought-next in-hands leave', 'data-verb': 'unravel', onclick: guard(() => callPower()),
    }, h('span', { class: 'thought-act', text: `${leave.power || '古いもの'}を呼んで、時の糸をほどく` })) : null,
    thoughtEl('in-hands'),
    h('div', { class: 'main' }, main.map(([k, t, f]) => h('button', { type: 'button', 'data-verb': k, onclick: guard(f), text: t }))),
    h('div', { class: 'minor' }, minor.map(([k, t, f]) => h('button', { type: 'button', 'data-verb': k, onclick: guard(f), text: t }))),
  ].filter(Boolean));
}
function guard(f) {
  return async (e) => {
    if (G.busy) return;
    try { await f(e); } catch (err) { fail(err); }
  };
}
function setShot(shot) {
  G.arriving = false;
  G.castShot = null;
  if (G.shot !== shot) { G.shot = shot; showPicture(); }
}

async function renderAll() {
  renderWhere();
  renderVerbs();
  renderDev();
  await showPicture();
  renderFigures();
}

/** 話の途中で場を離れる：会話はそこで終わり、絵のぼかしも解く。 */
function leaveTalk() {
  if (!G.talking) return;
  G.talking = false;
  for (const b of document.querySelectorAll('#read .choices:not(.spent)')) b.classList.add('spent');
  $('#stage').classList.remove('focus');
  renderFigures();
}

/** 時が移る：カーネルの pass（朝→昼→夕暮れ→夜→翌朝）。幕は下ろさず、絵の中で移ろう。 */
const PASS_WORD = { morning: '昼になるまで', midday: '日が傾くまで', evening: '夜が更けるまで', night: '夜が明けるまで' };
async function passHour() {
  leaveTalk();
  G.busy = true;
  try {
    const r = await act({ cmd: 'pass' });
    G.castShot = null; G.arriving = false;
    if (G.shot === 'approach' || G.shot === 'graveyard' || G.shot === 'shrine') G.shot = 'street';
    await refresh();
    await showPicture({ slow: true });
    const kids = [];
    if (r.days_passed) kids.push(para(G.scene.sky, 'lead'));
    for (const n of (r.news || []).slice(0, 3)) kids.push(para(undate(n.text)));
    if (kids.length) passage(kids);
    renderWhere(); renderVerbs(); renderFigures(); renderDev();
  } finally { G.busy = false; }
}

/** 宮廷・組合の使いに応える：会話として。答えとその言葉はカーネルの court.answer_texts。 */
function meetCourt(c, label) {
  if (G.busy) return;
  G.talking = { court: c.realm, label };
  renderFigures();
  showPicture();
  const kids = [h('div', { class: 'speaker-head' }, h('p', { class: 'speaker', text: label }))];
  for (const l of c.lines || []) kids.push(para(l, 'spoken'));
  const box = h('div', { class: 'choices' });
  for (const { key: k, text } of c.answer_texts || []) {
    box.append(h('button', {
      type: 'button', class: 'choice', 'data-key': k,
      onclick: guard(async () => {
        if (G.busy) return;
        G.busy = true;
        box.classList.add('spent');
        try {
          const r = await act({ cmd: 'court', realm: c.realm, answer: k });
          const after = [h('p', { class: 'you' }, h('span', { class: 'you-tag', text: 'あなた' }), text)];
          for (const l of r.said || []) after.push(para(l, 'spoken'));
          G.talking = false;
          await refresh();
          passage(after, 'talk');
          renderAll();
        } finally { G.busy = false; }
      }),
    }, h('span', { class: 'dash', text: '——' }), text));
  }
  kids.push(box);
  passage(kids, 'talk');
}

/** 刃物を持って来た者の跡をたどる（カーネルの trace。ひと足ずつ）。 */
async function followTrail() {
  leaveTalk();
  G.busy = true;
  try {
    const r = await act({ cmd: 'trace' });
    passage([h('p', { class: 'kicker', text: '跡をたどる' }), ...r.lines.map((l) => para(l, r.stopped ? 'quiet' : 'spoken'))], 'talk');
    await refresh();
    renderVerbs();
  } finally { G.busy = false; }
}

// ════════════════════════════════════════════════════════════════════ 話す

async function talkTo(id, opts) {
  if (G.busy) return;
  G.busy = true;
  try {
    const said = await act({ cmd: 'talk', person: id });
    G.arriving = false;
    if (G.shot === 'approach') G.shot = 'street';
    remember(said.speaker);
    const head = await speakerHead(id, said.speaker.name);
    if (said.scene === 'small_talk') {
      // すれ違う人：ひと言
      passage([head, ...said.lines.map((l) => para(l, 'spoken'))], 'talk');
      G.busy = false;
      return;
    }
    G.talking = { id, scene: said.scene, label: labelFor(id, said.speaker.name), lastChoice: null, head, calledOut: !!(opts && opts.calledOut) };
    renderFigures();
    showPicture();
    renderSaid(said, null);
  } catch (e) { G.busy = false; fail(e); return; }
  G.busy = false;
}

/** 話し相手が誰か：呼び名、この土地との関わり、見て分かること（年、からだの具合）。カーネルの person と scene から。 */
async function speakerHead(id, name) {
  let p = null;
  try { p = await ask({ cmd: 'person', id }); } catch (e) { /* 名だけで */ }
  const bits = [];
  if (p) {
    if (p.home && p.home.id === here()) bits.push(`${p.home.name}に暮らす`);
    else if (p.home) bits.push(`${p.home.name}から来ている`);
    if (typeof p.age === 'number') bits.push(`${kan(p.age)}歳`);
    if (p.health && p.health.text) bits.push(p.health.text);
  }
  const STATE = { with_child: '身重', mourning: '喪に服している' };
  for (const o of G.scene.ongoing || []) {
    if (STATE[o.kind] && (o.people || [])[0] && o.people[0].id === id) bits.push(STATE[o.kind]);
  }
  return h('div', { class: 'speaker-head' },
    h('p', { class: 'speaker', text: p && p.label ? p.label : labelFor(id, name) }),
    bits.length ? h('p', { class: 'speaker-sub', text: bits.join('　') }) : null);
}

function labelFor(id, name) {
  const p = (G.scene.people || []).find((x) => x.id === id);
  if (p) return p.label;
  if (G.labels[id]) return G.labels[id];
  const m = G.met[id];
  return m && m.label ? m.label : given(name);
}

function remember(speaker) {
  if (!speaker || speaker.figure) return;
  const prev = G.met[speaker.id] || {};
  G.met[speaker.id] = { name: speaker.name, label: labelFor(speaker.id, speaker.name) || prev.label, place: here(), day: G.sum.day, date: G.sum.date };
  writeSave();
}

function renderSaid(said, chosen) {
  const kids = [];
  if (!chosen) kids.push(G.talking.head || h('p', { class: 'speaker', text: G.talking.label }));
  if (chosen) kids.push(h('p', { class: 'you' }, h('span', { class: 'you-tag', text: 'あなた' }), `「${chosen}」`));
  if (chosen) kids.push(h('p', { class: 'speaker again', text: G.talking.label }));
  for (const l of said.lines) kids.push(para(l, 'spoken'));
  const box = h('div', { class: 'choices' });
  if (!said.ended && said.choices.length) {
    for (const c of said.choices) {
      box.append(h('button', {
        type: 'button', class: 'choice', 'data-key': c.key,
        onclick: guard(async () => {
          if (G.busy) return;
          G.busy = true;
          box.classList.add('spent');
          try {
            const next = await act({ cmd: 'say', choice: c.key });
            G.talking.lastChoice = c;
            renderSaid(next, c.text);
          } finally { G.busy = false; }
        }),
      }, h('span', { class: 'dash', text: '——' }), c.text));
    }
    // 答えるかどうかは、あなたが決める：呼びとめられても、通り過ぎてよい
    if (!chosen) {
      const word = G.talking.calledOut ? '会釈だけして、通り過ぎる' : '話を切り上げる';
      box.append(h('button', {
        type: 'button', class: 'choice pass-by', 'data-key': 'pass_by',
        onclick: guard(() => walkPast(box, word)),
      }, h('span', { class: 'dash', text: '——' }), word));
    }
    kids.push(box);
  }
  passage(kids, 'talk');
  if (said.ended) endTalk(said);
}

/** 呼びとめられて、答えずに通り過ぎる。カーネルには何も頼まない（言葉を交わしていないので）。 */
function walkPast(box, word) {
  box.classList.add('spent');
  passage([h('p', { class: 'you' }, h('span', { class: 'you-tag', text: 'あなた' }), word + '。')], 'talk');
  G.talking = false;
  document.body.classList.remove('talking');
  $('#stage').classList.remove('focus');
  renderAll();
}

async function endTalk(said) {
  const conv = G.talking;
  const after = [];
  if (said.offer) {
    const target = said.offer_target && said.offer_target.person != null ? said.offer_target.person : null;
    // 魔法使いの頭に浮かんだ術の形。これが次にすることになる（手もとに残る）
    G.thought = { working: said.offer, target, origin: conv ? `${conv.label}との話から` : '', words: said.offer.words, place: here() };
    after.push(thoughtEl('passage-thought'));
  }
  if (said.watch) {
    const folk = ((G.magic && G.magic.folk_here) || []).find((f) => f.key === said.watch);
    after.push(h('div', { class: 'choices' }, h('button', {
      type: 'button', class: 'choice gold', onclick: guard(() => analyse(said.watch)),
    }, h('span', { class: 'dash', text: '——' }), `${folk ? folk.name : 'その所作'}を、ほどいてみる`)));
  }
  G.talking = false;
  await refresh();
  if (after.length) passage(after, 'talk');
  renderAll();
}

// 向こうから来る人：着いて少しすると、最初の一人が声をかけてくる
async function letThemCome() {
  const ap = (G.scene.approach || [])[0];
  if (!ap) return;
  const key = `${here()}:${G.sum.player.arrived}:${ap.person}`;
  if (G.autoTalked[key]) return;
  G.autoTalked[key] = true;
  const blocked = () => G.busy || G.talking || !$('#loom').hidden || !$('#sheet').hidden || document.body.classList.contains('veiled');
  // まず、その人がこちらに気づいて、呼びかけようとする（絵の中で）
  await sleep(1600);
  if (blocked()) return;
  const fig = document.querySelector(`#figures .figure.near[data-id="${ap.person}"]`);
  if (fig) fig.classList.add('calls');
  await sleep(1500);
  if (blocked()) return;
  await talkTo(ap.person, { calledOut: true });
}

// ════════════════════════════════════════════════════════════════════ 術を編む

const PERSON_LEVEL = ['thing', 'person', 'house'];
const QCHAR = { water: '水', fire: '火', warmth: '温', growth: '実', life: '命', fever: '病', matter: '物', memory: '憶', feeling: '心', ground: '地', mana: '気', star: '星', time: '時' };
const HOW = [
  { key: 'plain', name: '隠さずに' },
  { key: 'send_away', name: '家の者を口実で外へ出して' },
  { key: 'proxy', name: '前に置いてきた品を通して' },
  { key: 'land', name: '並の術者のように、土地から汲んで' },
  { key: 'slow', name: '三日がかりの儀式に見せて' },
];
const PROPS = [
  ['density', '重さ', ['ごく軽い', '軽い', 'ほどほどの重さの', '重い', 'ずっしり重い']],
  ['hardness', '硬さ', ['ごく柔らかい', '柔らかい', 'ほどほどの硬さの', '硬い', 'ごく硬い']],
  ['lustre', '艶', ['くすんだ', '鈍く光る', 'ほのかに光る', '艶のある', 'まばゆく光る']],
  ['colour', '色', ['白っぽい', '淡い色の', '中ほどの色の', '濃い色の', '黒っぽい']],
  ['melting', '融け', ['火に強い', '融けにくい', 'ほどほどに融ける', '融けやすい', 'すぐ融ける']],
  ['corrosion', '錆び', ['すぐ錆びる', '錆びやすい', 'ほどほどの', '錆びにくい', '決して錆びない']],
  ['workability', '細工', ['扱いにくい', '扱いづらい', 'ほどほどに扱える', '扱いやすい', '思いのままになる']],
];
const LEVELS = [10, 30, 50, 70, 90];

const L = {
  working: { op: 'remove', quantity: 'fever', scope: 'person', duration: 'instant', power: 2, share: 0 },
  target: null, venue: 'beside', slot: 'midday', how: 'plain', props: null, origin: null, expect: null,
  raf: 0, pending: 0, glow: 0,
};

function openLoom(preset) {
  if (G.talking) return;
  setShotQuiet();
  if (preset && preset.working) {
    const w = preset.working;
    L.working = { op: w.op, quantity: w.quantity, scope: w.scope, duration: w.duration, power: w.power || 2, share: w.share || 0 };
  }
  if (preset && 'target' in preset) L.target = preset.target;
  L.origin = preset && preset.origin ? preset.origin : null;
  if (L.slot === 'midday') L.slot = G.scene.slot || 'midday';
  if (preset && preset.working) L.venue = PERSON_LEVEL.includes(L.working.scope) ? 'beside' : ['growth', 'water', 'ground', 'warmth'].includes(L.working.quantity) ? 'field' : 'outside';
  $('#loom').hidden = false;
  document.body.classList.add('weaving');
  renderFigures();
  renderSpines();
  renderLoom();
  foresee();
  startSigil();
  if (!G.loomSeen) { G.loomSeen = true; shimmerTokens(); }
}
function setShotQuiet() { G.arriving = false; if (G.shot === 'approach') { G.shot = 'street'; showPicture(); } }

function closeLoom() {
  $('#loom').hidden = true;
  $('#fan').hidden = true;
  document.body.classList.remove('weaving');
  cancelAnimationFrame(L.raf); L.raf = 0;
  renderFigures();
}

/** 術の向かう先になりうる人：ここに見えている人、病む人、言葉を交わした人。 */
function targetCandidates() {
  const sc = G.scene, out = new Map();
  const add = (id, name, hint) => { if (id === null || id === undefined || out.has(id)) return; out.set(id, { key: id, text: labelFor(id, name), hint }); };
  for (const o of sc.ongoing || []) {
    if (!['ill', 'bedridden', 'failing', 'with_child', 'newborn'].includes(o.kind)) continue;
    const p = o.people && o.people[0];
    if (p) add(p.id, p.name, { ill: '病んでいる', bedridden: '床に就いている', failing: '足腰が弱っている', with_child: '身重', newborn: '生まれたばかり' }[o.kind]);
  }
  for (const a of sc.approach || []) add(a.person, a.name);
  for (const p of sc.people || []) add(p.id, p.name);
  for (const m of sc.mages || []) add(m.person, m.name, m.role);
  for (const [id, m] of Object.entries(G.met)) if (m.place === here()) add(Number(id), m.name, '言葉を交わした');
  return Array.from(out.values()).slice(0, 18);
}

/** 術の言葉の一つ。下の小さな点は、ほかに入りうる語の数と、いまの位置（ほかの語と入れ替えられることが、見て分かるように）。 */
function tokenEl(kind, text, opts) {
  let pips = null;
  try {
    const o = optionsFor(kind).opts;
    if (o.length > 1) {
      const n = Math.min(o.length, 9);
      const at = Math.max(0, o.findIndex((x) => x.cur));
      pips = h('span', { class: 'pips', 'aria-hidden': 'true' }, Array.from({ length: n }, (_, i) => h('i', { class: i === Math.min(at, n - 1) ? 'on' : null })));
    }
  } catch (e) { /* 語の一覧が出せなければ、点は描かない */ }
  return h('button', {
    type: 'button', class: 'tok tok-' + kind + (opts && opts.empty ? ' empty' : ''), 'data-tok': kind,
    title: 'ほかの言葉に替える', onclick: (e) => openFan(kind, e.currentTarget),
  }, h('span', { class: 'tok-text', text }), pips);
}

/** はじめて術を編むとき：言葉の一つ一つが、ほかの言葉にゆらいでから元に戻る。 */
async function shimmerTokens() {
  const toks = Array.from(document.querySelectorAll('#stanza .tok'));
  for (const [i, t] of toks.entries()) {
    const kind = t.dataset.tok;
    let o;
    try { o = optionsFor(kind).opts; } catch (e) { continue; }
    if (o.length < 2) continue;
    const label = t.querySelector('.tok-text');
    const orig = label.textContent;
    const others = o.filter((x) => !x.cur).slice(0, 2).map((x) => x.text);
    setTimeout(async () => {
      t.classList.add('shimmer');
      for (const word of others) { if (!t.isConnected) return; label.textContent = word; await sleep(260); }
      if (t.isConnected) label.textContent = orig;
      await sleep(400);
      t.classList.remove('shimmer');
    }, 700 + i * 260);
  }
}
function nameOf(list, key) { const x = (list || []).find((i) => i.key === key); return x ? x.name : key; }

function renderLoom() {
  const M = G.magic;
  const w = L.working;
  const tc = targetCandidates();
  const tgt = L.target !== null ? (tc.find((c) => c.key === L.target) || { text: labelFor(L.target, G.met[L.target] ? G.met[L.target].name : '') }) : null;
  const needsTarget = PERSON_LEVEL.includes(w.scope);
  const lineA = h('p', { class: 'line-a' },
    tokenEl('slot', SLOT_WORD[L.slot]), '、',
    tokenEl('venue', nameOf(M.venues, L.venue)), 'で',
    needsTarget || L.target !== null ? ['、', tokenEl('target', tgt ? tgt.text : '誰に向ける？', { empty: !tgt }), tgt ? 'に' : ''] : null);
  const lineB = h('p', { class: 'line-b' },
    tokenEl('quantity', nameOf(M.quantities, w.quantity)), h('span', { class: 'wo', text: 'を' }), tokenEl('op', nameOf(M.ops, w.op)));
  const multi = ['house', 'place', 'region'].includes(w.scope);
  const lineC = h('p', { class: 'line-c' },
    tokenEl('scope', nameOf(M.scopes, w.scope)), h('span', { class: 'sep', text: '　' }),
    tokenEl('duration', nameOf(M.durations, w.duration)), h('span', { class: 'sep', text: '　' }),
    tokenEl('power', (M.powers[w.power - 1] || {}).name || ''),
    multi ? [h('span', { class: 'sep', text: '　' }), tokenEl('share', w.share && w.share < 100 ? `${kan(Math.round(w.share / 10))}割に` : 'みなに')] : null);
  const lineD = h('p', { class: 'line-d' }, tokenEl('how', HOW.find((x) => x.key === L.how).name));
  const matter = w.quantity === 'matter' && (w.op === 'add' || w.op === 'change');
  let lineE = null;
  if (matter) {
    if (!L.props) L.props = { density: 50, hardness: 50, lustre: 50, colour: 50, melting: 50, corrosion: 50, workability: 50 };
    lineE = h('p', { class: 'line-e' }, PROPS.map(([k, , words], i) => [i ? '、' : '', tokenEl('prop:' + k, words[LEVELS.indexOf(L.props[k])] || words[2])]), '物');
  }
  $('#stanza').replaceChildren(...[lineA, lineB, lineC, lineE, lineD].filter(Boolean));
  $('#origin').replaceChildren(L.origin ? h('p', { text: L.origin }) : '');
  renderLoomFoot();
}

function renderSpines() {
  const g = G.grimoire || [];
  $('#spines').replaceChildren(
    h('p', { class: 'spines-head', text: '覚えている術' }),
    h('div', { class: 'spine-row' }, g.map((x) => h('button', {
      type: 'button', class: 'spine', title: x.origin,
      onclick: () => { L.working = Object.assign({}, x.working); L.origin = x.origin; if (!PERSON_LEVEL.includes(x.working.scope)) L.target = null; renderLoom(); foresee(); },
    }, x.name))),
    h('div', { id: 'spines-foot' }),
  );
}

function renderLoomFoot() {
  const folk = (G.magic.folk_here || []);
  const known = new Set((G.grimoire || []).map((x) => x.name));
  const items = folk.filter((f) => !known.has(f.name));
  ($('#spines-foot') || $('#loom-foot')).replaceChildren(...[
    items.length ? h('div', { class: 'folk' },
      h('p', { class: 'folk-head', text: 'この土地に伝わる術' }),
      items.map((f) => h('div', { class: 'folk-item' },
        h('button', { type: 'button', class: 'folk-name', title: 'ほどいてみる（数日かかる）', onclick: guard(() => analyse(f.key)), text: f.name }),
        h('span', { class: 'folk-keeper', text: f.keeper ? `${labelFor(f.keeper.id, f.keeper.name)}が守る` : '' })))) : null,
    h('p', { class: 'foot-links' },
      h('button', { type: 'button', class: 'link', onclick: () => { closeLoom(); openNotebook(); }, text: '覚え書きをめくる' })),
  ].filter(Boolean));
}

/** 一つの語に、ほかに何が入りうるか。 */
function optionsFor(kind) {
  const M = G.magic;
  const w = L.working;
  let opts = [], pick = null;
  const list = (arr, key) => arr.map((x) => ({ key: x.key, text: x.name, cur: x.key === key }));
  switch (kind) {
    case 'slot': opts = ['morning', 'midday', 'evening', 'night'].map((k) => ({ key: k, text: SLOT_WORD[k], cur: k === L.slot })); pick = (k) => { L.slot = k; }; break;
    case 'venue': opts = list(M.venues, L.venue); pick = (k) => { L.venue = k; }; break;
    case 'target': opts = targetCandidates().map((c) => ({ key: c.key, text: c.text, hint: c.hint, cur: c.key === L.target })); opts.push({ key: null, text: '誰にも向けない', cur: L.target === null }); pick = (k) => { L.target = k; }; break;
    case 'quantity': opts = list(M.quantities, w.quantity); pick = (k) => { w.quantity = k; }; break;
    case 'op': opts = list(M.ops, w.op); pick = (k) => { w.op = k; }; break;
    case 'scope': opts = list(M.scopes, w.scope); pick = (k) => { w.scope = k; }; break;
    case 'duration': opts = list(M.durations, w.duration); pick = (k) => { w.duration = k; }; break;
    case 'power': opts = M.powers.map((p, i) => ({ key: i + 1, text: p.name, cur: w.power === i + 1 })); pick = (k) => { w.power = k; }; break;
    case 'share': opts = [0, 10, 30, 50, 70].map((v) => ({ key: v, text: v ? `${kan(v / 10)}割に` : 'みなに', cur: (w.share || 0) === v })); pick = (k) => { w.share = k; }; break;
    case 'how': opts = HOW.map((x) => ({ key: x.key, text: x.name, cur: x.key === L.how })); pick = (k) => { L.how = k; }; break;
    default:
      if (kind.startsWith('prop:')) {
        const pk = kind.slice(5), def = PROPS.find((p) => p[0] === pk);
        opts = LEVELS.map((v, i) => ({ key: v, text: def[2][i], cur: L.props[pk] === v }));
        pick = (k) => { L.props[pk] = k; };
      }
  }
  return { opts, pick };
}

function openFan(kind, anchor) {
  const fan = $('#fan');
  const { opts, pick } = optionsFor(kind);
  fan.replaceChildren(...opts.map((o) => h('button', {
    type: 'button', class: 'fan-opt' + (o.cur ? ' cur' : ''),
    onclick: () => { pick(o.key); fan.hidden = true; renderLoom(); foresee(); },
  }, o.text, o.hint ? h('small', { text: o.hint }) : null)));
  fan.dataset.kind = kind;
  fan.hidden = false;
  const r = anchor.getBoundingClientRect(), lr = $('#loom').getBoundingClientRect();
  fan.style.left = Math.max(12, Math.min(r.left - lr.left + r.width / 2, lr.width - 12)) + 'px';
  fan.style.top = (r.bottom - lr.top + 10) + 'px';
}

function loomReq(cmd) {
  const req = { cmd, working: Object.assign({}, L.working), venue: L.venue, slot: L.slot };
  if (!req.working.share) delete req.working.share;
  if (L.target !== null && L.target !== undefined) req.target = L.target;
  if (L.how === 'send_away') req.send_away = true;
  if (L.how === 'proxy') req.proxy = true;
  if (L.how === 'land') req.hide = 'land';
  if (L.how === 'slow') req.hide = 'slow';
  if (L.working.quantity === 'matter' && (L.working.op === 'add' || L.working.op === 'change') && L.props) req.props = Object.assign({}, L.props);
  return req;
}

/** 魔法使い自身の見立て（カーネルの compose。理論による予想なので、外れうる）。 */
async function foresee() {
  const my = ++L.pending;
  const box = $('#foresight');
  const needsTarget = PERSON_LEVEL.includes(L.working.scope) && (L.target === null || L.target === undefined);
  $('#release').disabled = needsTarget;
  $('#release').title = needsTarget ? '誰に向けるかを決める' : '';
  let x;
  try { x = await ask(loomReq('compose')); } catch (e) { if (my === L.pending) box.replaceChildren(para('うまく思い描けない。', 'thought')); return; }
  if (my !== L.pending) return;
  L.expect = x;
  const kids = [h('p', { class: 'kicker', text: 'あなたの見立て' })];
  kids.push(para(x.expectation.text, 'thought'));
  if (x.effect && x.effect.text) kids.push(h('p', { class: 'vision' }, h('span', { class: 'mark', text: '思い描くのは、' }), x.effect.text));
  else if (needsTarget) kids.push(para('向ける相手が、まだ決まっていない。', 'vision dim'));
  const cost = [`気は、${x.expectation.cost_words}。`];
  if (x.expectation.from_land > 0) cost.push('身の内だけでは足りず、土地からも汲むことになる。');
  kids.push(para(cost.join(''), 'cost'));
  const seen = x.would_be_seen_by;
  let seenText;
  if (!seen || !seen.count) seenText = 'いまなら、誰の目にも触れないだろう。';
  else {
    const names = seen.people.slice(0, 3).map((p) => given(p.name));
    const rest = seen.count - names.length;
    const kids2 = seen.count - seen.adults;
    seenText = `${names.join('、')}${rest > 0 ? `、ほか${kan(rest)}人` : ''}が、見るかもしれない。${kids2 > 0 && kids2 === seen.count ? 'みな子どもだ。' : ''}`;
  }
  kids.push(para(seenText, 'seen'));
  if (G.dev) kids.push(h('pre', { class: 'devline', text: `cost ${x.expectation.cost} self ${x.expectation.from_self} land ${x.expectation.from_land} sense ${x.expectation.sense}${x.effect ? ` lives ${x.effect.lives} deaths ${x.effect.deaths} perceived ${x.effect.perceived}` : ''}` }));
  box.replaceChildren(...kids);
}

async function release() {
  if (G.busy) return;
  const req = loomReq('cast');
  if (PERSON_LEVEL.includes(req.working.scope) && req.target === undefined) return;
  G.busy = true;
  $('#release').classList.add('going');
  L.glow = 1;
  await sleep(650);
  closeLoom();
  $('#release').classList.remove('going');
  // 場所の絵：畑なら畑、祠なら祠、村の外なら外。まず、術の前のその場所を、その刻限で
  G.castShot = { field: 'field', shrine: 'shrine', outside: req.slot === 'night' ? 'night_outside' : 'approach', road: 'approach' }[req.venue] || null;
  await showPicture({ override: { time: SLOT_TIME[req.slot] || Stage.want.time } });
  await sleep(1000);
  let r;
  try { r = await act(req); } catch (e) { G.busy = false; fail(e); return; }
  G.deeds.push(r.event);
  G.deedDay[r.event] = G.sum.day;
  G.thought = null;
  writeSave();
  spell(req.working.quantity, r.outcome, req.working.scope);
  await sleep(1400);
  // そして、術のあとの世界：畑が起き直る、家が焼け落ちる……（ゆっくり移ろう）
  await refresh();
  await showPicture({ slow: true });
  await sleep(600);
  const kids = [
    h('p', { class: 'working-words', text: `「${r.working.words}」` }),
    para(r.seen, 'seen-result'),
  ];
  const told = undate(r.chronicle_public || '');
  if (told && told !== r.seen) kids.push(para(told));
  const wit = r.witnesses || [];
  kids.push(para(wit.length ? `見ていたのは、${wit.slice(0, 4).map((p) => labelFor(p.id, p.name)).join('、')}${wit.length > 4 ? `、ほか${kan(wit.length - 4)}人` : ''}。` : '誰も見ていなかった。', 'quiet'));
  G.lastAside = r.chronicle_omniscient || null;
  if (G.dev) kids.push(h('pre', { class: 'devline', text: `outcome ${r.outcome} drawn ${r.drawn} land ${r.land_drawn} self ${r.mana.self} land ${r.mana.land}${r.chronicle_omniscient ? ' · aside: ' + r.chronicle_omniscient : ''}` }));
  kids.push(h('p', { class: 'note-link' }, h('button', { type: 'button', class: 'link', onclick: () => openNotebook(), text: '覚え書きに、一行増えた。' })));
  passage(kids, 'cast');
  renderAll();
  if (r.drawn > 0) flashSense('self');
  if (r.land_drawn > 0) flashSense('land');
  G.busy = false;
}

// ── 印：組み方に応じて描かれる円
function startSigil() {
  const cv = $('#sigil');
  const dpr = window.devicePixelRatio || 1;
  const size = Math.round(cv.getBoundingClientRect().width || 300);
  cv.width = size * dpr; cv.height = size * dpr;
  const g = cv.getContext('2d');
  const t0 = performance.now();
  cancelAnimationFrame(L.raf);
  const frame = (now) => {
    L.raf = requestAnimationFrame(frame);
    const t = (now - t0) / 1000;
    drawSigil(g, size * dpr, t);
  };
  L.raf = requestAnimationFrame(frame);
}

function drawSigil(g, S, t) {
  const w = L.working, x = L.expect;
  const col = Q_COLOR[w.quantity] || [230, 230, 230];
  const sense = x ? x.expectation.sense : 'unsure';
  const steady = sense === 'should_hold' ? 1 : sense === 'unsure' ? 0.75 : sense === 'short_of_mana' ? 0.45 : 0.25;
  const flick = sense === 'unsure' ? 0.85 + 0.15 * Math.sin(t * 7.3) * Math.sin(t * 3.1) : 1;
  const c = S / 2;
  const R = S * ({ thing: 0.22, person: 0.27, house: 0.32, place: 0.38, region: 0.44 }[w.scope] || 0.3);
  const lw = S * 0.0035 * (w.power === 3 ? 1.9 : w.power === 1 ? 0.65 : 1.1);
  const rgba = (a) => `rgba(${col[0]},${col[1]},${col[2]},${a})`;
  L.glow = Math.max(0, L.glow * 0.97);
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.clearRect(0, 0, S, S);
  // 地の光
  const bg = g.createRadialGradient(c, c, 0, c, c, S * 0.5);
  bg.addColorStop(0, rgba(0.1 * steady + 0.25 * L.glow)); bg.addColorStop(1, rgba(0));
  g.fillStyle = bg; g.fillRect(0, 0, S, S);
  g.save(); g.translate(c, c);
  const durN = { instant: 0, day: 1, season: 2, year: 3, lasting: 4 }[w.duration] || 0;
  const spin = t * (0.25 / (1 + durN));
  // 外の輪
  g.strokeStyle = rgba(0.75 * steady * flick); g.lineWidth = lw;
  g.beginPath(); g.arc(0, 0, R, 0, Math.PI * 2); g.stroke();
  // 持続：細い同心の輪
  for (let i = 1; i <= durN; i++) {
    g.strokeStyle = rgba(0.32 * steady); g.lineWidth = lw * 0.45;
    g.setLineDash([S * 0.004 * i, S * 0.012]);
    g.beginPath(); g.arc(0, 0, R + S * 0.018 * i, spin * (i % 2 ? 1 : -1), spin * (i % 2 ? 1 : -1) + Math.PI * 2); g.stroke();
  }
  g.setLineDash([]);
  // 操作の形
  g.strokeStyle = rgba(0.62 * steady * flick); g.lineWidth = lw * 0.8;
  const n = 12;
  g.beginPath();
  switch (w.op) {
    case 'add': for (let i = 0; i < n; i++) { const a = (i / n) * Math.PI * 2 + spin; g.moveTo(Math.cos(a) * R * 0.62, Math.sin(a) * R * 0.62); g.lineTo(Math.cos(a) * R * 0.95, Math.sin(a) * R * 0.95); } break;
    case 'remove': for (let i = 0; i < n; i++) { const a = (i / n) * Math.PI * 2 - spin; g.moveTo(Math.cos(a) * R * 0.95, Math.sin(a) * R * 0.95); g.lineTo(Math.cos(a + 0.12) * R * 0.66, Math.sin(a + 0.12) * R * 0.66); } break;
    case 'move': for (let i = 0; i < 3; i++) { const a = (i / 3) * Math.PI * 2 + spin * 2; g.moveTo(Math.cos(a) * R * 0.5, Math.sin(a) * R * 0.5); g.arc(0, 0, R * 0.78, a, a + 1.6); } break;
    case 'hold': for (let i = 0; i < 3; i++) { g.moveTo(R * (0.55 + i * 0.12), 0); g.arc(0, 0, R * (0.55 + i * 0.12), 0, Math.PI * 2); } break;
    case 'change': for (let i = 0; i < 3; i++) { const a = (i / 3) * Math.PI + spin; g.moveTo(Math.cos(a) * R * 0.82, Math.sin(a) * R * 0.82); g.ellipse(0, 0, R * 0.82, R * 0.32, a, 0, Math.PI * 2); } break;
    default: g.moveTo(-R * 0.8, 0); g.quadraticCurveTo(0, -R * 0.55, R * 0.8, 0); g.quadraticCurveTo(0, R * 0.55, -R * 0.8, 0); break; // 知る：目
  }
  g.stroke();
  // 芯の字
  g.fillStyle = rgba(0.85 * steady * flick + 0.15 * L.glow);
  g.font = `${Math.round(S * 0.16)}px "Yu Mincho","YuMincho","Hiragino Mincho ProN","Noto Serif CJK JP","Noto Serif JP",serif`;
  g.textAlign = 'center'; g.textBaseline = 'middle';
  g.fillText(QCHAR[w.quantity] || '', 0, S * 0.006);
  // 力：まわりを巡る粒
  const dots = w.power * 5;
  for (let i = 0; i < dots; i++) {
    const a = (i / dots) * Math.PI * 2 + spin * 3;
    g.fillStyle = rgba(0.7 * steady);
    g.beginPath(); g.arc(Math.cos(a) * R * 1.0, Math.sin(a) * R * 1.0, S * 0.004 * (w.power === 3 ? 1.4 : 1), 0, Math.PI * 2); g.fill();
  }
  // 見立てがつかないとき、輪が欠ける
  if (sense === 'nothing_to_act_on') {
    g.strokeStyle = 'rgba(14,16,22,0.9)'; g.lineWidth = lw * 3;
    g.beginPath(); g.arc(0, 0, R, 0.4 + t * 0.1, 1.3 + t * 0.1); g.stroke();
  }
  g.restore();
}

async function analyse(key) {
  if (G.busy) return;
  G.busy = true;
  let r;
  try { r = await act({ cmd: 'analyse', working: key }); } catch (e) { G.busy = false; fail(e); return; }
  await refresh({ grimoire: true });
  G.busy = false;
  if (!$('#loom').hidden) closeLoom();
  passage([
    h('p', { class: 'kicker', text: `${r.name}をほどく` }),
    para(r.form, 'quiet'),
    para(r.core),
    h('p', { class: 'offer' }, '覚えている術に、ひとつ加わった。', h('span', { class: 'working-words', text: `「${r.working.words}」` })),
  ], 'cast');
  renderAll();
}

// ════════════════════════════════════════════════════════════════════ 時を過ごす

function openSheet(cls, ...kids) {
  const sh = $('#sheet');
  $('#sheet-body').className = cls || '';
  $('#sheet-body').replaceChildren(h('button', { type: 'button', class: 'close', onclick: closeSheet, text: '閉じる' }), ...kids.filter((k) => k !== null && k !== undefined));
  sh.hidden = false;
  document.body.classList.add('sheeted');
  renderFigures();
}
function closeSheet() {
  $('#sheet').hidden = true;
  document.body.classList.remove('sheeted');
  renderFigures();
}

const STAYS = [
  [1, 'ひと晩、ここに泊まる'], [7, '七日ほど、ここに留まる'], [90, 'ひと季節を、ここで過ごす'],
  [360, '一年を、ここで過ごす'], [3600, '十年を、ここで過ごす'], [10800, '三十年を、ここで過ごす'], [36000, '百年を、ここで過ごす'],
];
const DWELL = [
  ['practice', '治し手として働きながら'], ['study', '書きつけと向き合いながら'], ['teach', '術を教えながら'], ['neighbour', 'ただの隣人として'],
];

function openTime() {
  setShotQuiet();
  const sc = G.scene;
  const hour = PASS_WORD[sc.slot_key || sc.slot];
  openSheet('time',
    h('h2', { text: '時を過ごす' }),
    h('p', { class: 'sub', text: `${G.scene.name}で。` }),
    h('div', { class: 'stays ladder' },
      hour ? h('button', { type: 'button', class: 'stay hour', 'data-verb': 'hour', onclick: guard(() => { closeSheet(); return passHour(); }) }, `${hour}、ここにいる`) : null,
      STAYS.map(([d, t]) => h('button', { type: 'button', class: 'stay', 'data-days': d, onclick: guard(() => passTime({ cmd: 'wait', days: d })) }, t))),
    h('h3', { text: '腰を落ち着ける' }),
    h('div', { class: 'dwells' }, DWELL.map(([k, t]) => h('p', { class: 'dwell' },
      h('span', { text: t }),
      h('button', { type: 'button', class: 'link', 'data-role': k, 'data-days': 360, onclick: guard(() => passTime({ cmd: 'dwell', role: k, days: 360 })) }, '一年'),
      h('button', { type: 'button', class: 'link', 'data-role': k, 'data-days': 3600, onclick: guard(() => passTime({ cmd: 'dwell', role: k, days: 3600 })) }, '十年')))),
    h('h3', { text: '考えて過ごす' }),
    studyLine(),
  );
}

let studyState = { topic: 'growth', days: 7 };
function studyLine() {
  const M = G.magic;
  const topics = [...M.quantities.map((q) => ({ key: q.key, text: q.name })), ...M.ops.map((o) => ({ key: o.key, text: `「${o.name}」こと` })), { key: 'scale', text: '術の大きさ' }, { key: 'precision', text: '術の細かさ' }];
  const cur = topics.find((t) => t.key === studyState.topic) || topics[0];
  const sel = h('select', { class: 'quiet-select', 'aria-label': '何について', onchange: (e) => { studyState.topic = e.target.value; } }, topics.map((t) => h('option', { value: t.key, selected: t.key === cur.key ? true : null, text: t.text })));
  const dsel = h('select', { class: 'quiet-select', 'aria-label': 'どれほど', onchange: (e) => { studyState.days = Number(e.target.value); } }, [[7, '七日'], [30, 'ひと月'], [90, 'ひと季節']].map(([d, t]) => h('option', { value: d, selected: d === studyState.days ? true : null, text: t })));
  return h('p', { class: 'study' }, sel, h('span', { text: 'のことを、' }), dsel, h('span', { text: '考えて過ごす。' }),
    h('button', { type: 'button', class: 'link', onclick: guard(() => passTime({ cmd: 'study', topic: studyState.topic, days: studyState.days })) }, 'そうする'));
}

/** 時を過ごす：絵が移ろい、そのあいだに起きたことが届く。 */
async function passTime(req) {
  leaveTalk();
  if (G.busy) return;
  G.busy = true;
  closeSheet();
  const before = { date: G.sum.date, year: G.sum.year, day: G.sum.day, season: G.scene.season };
  const veil = openVeil('passage');
  const vi = $('#veil-inner');
  vi.replaceChildren(
    h('p', { class: 'v-date from', text: before.date }),
  );
  let r;
  try { r = await act(req); } catch (e) { G.busy = false; closeVeil(); fail(e); return; }
  const yearsPassed = (r.day !== undefined ? r.day : (r.to || G.sum.day)) - before.day;
  // 季節の移ろいを、絵で
  const steps = Math.min(4, Math.floor(yearsPassed / 90));
  // 幕の向こうで季節が巡る（カーネルの季節の順に。畑はその季節の姿で）
  const ORDER = [['spring', 'growing'], ['summer', 'growing'], ['autumn', 'ripe'], ['winter', 'fallow']];
  let si = Math.max(0, ['spring', 'summer', 'autumn', 'winter'].indexOf(SEASON_KEY[before.season] || 'summer'));
  for (let i = 0; i < steps; i++) {
    si = (si + 1) % 4;
    const [season, fieldState] = ORDER[si];
    await showPicture({ override: { season, fieldState, damage: null, falling: null, weather: season === 'winter' ? 'snow' : 'clear', time: i % 2 ? 'dusk' : 'day' }, slow: true });
    await sleep(900);
  }
  await refresh();
  G.castShot = null;
  if (G.shot === 'approach') G.shot = 'street';
  await showPicture({ slow: true });
  vi.append(h('p', { class: 'v-date to', text: G.sum.date }));
  // 届いた知らせ
  const lines = [];
  if (r.observations) for (const o of r.observations.slice(-3)) lines.push({ text: o, cls: 'obs' });
  if (r.yours) for (const y of r.yours.slice(0, 4)) lines.push({ text: y.text, cls: 'yours' });
  const news = pickNews(r.news || [], yearsPassed);
  for (const n of news) lines.push({ text: n.text, date: yearsPassed > 360 ? n.date.split(' ')[0] : null });
  const list = h('div', { class: 'v-news' });
  vi.append(list);
  for (const l of lines) {
    list.append(h('p', { class: 'v-line ' + (l.cls || '') }, l.date ? h('span', { class: 'v-when', text: l.date }) : null, undate(l.text)));
    vi.scrollTo({ top: vi.scrollHeight, behavior: 'smooth' });
    await sleep(380);
  }
  const goneLines = await whoIsGone(yearsPassed);
  for (const g of goneLines) list.append(h('p', { class: 'v-line gone', text: g }));
  vi.append(h('p', { class: 'v-go' }, h('button', { type: 'button', class: 'primary', onclick: () => { closeVeil(); afterArrival({ passed: yearsPassed }); }, text: '顔を上げる' })));
  vi.scrollTo({ top: vi.scrollHeight, behavior: 'smooth' });
  void veil;
  G.busy = false;
}

/** 長い時の中から、残る出来事だけを選ぶ。 */
function pickNews(news, days) {
  const local = news.filter((n) => n.local);
  const big = news.filter((n) => n.sig >= 3);
  let pool = days > 360 ? big.concat(local.filter((n) => n.sig >= 2 && !big.includes(n))) : local.filter((n) => n.sig >= 2).concat(news.filter((n) => !n.local && n.sig >= 2));
  if (!pool.length) pool = news.slice();
  pool.sort((a, b) => a.day - b.day);
  const max = days > 3000 ? 6 : days > 300 ? 5 : 4;
  if (pool.length <= max) return pool;
  const out = [];
  for (let i = 0; i < max; i++) out.push(pool[Math.floor((i * (pool.length - 1)) / (max - 1))]);
  return out;
}

/** 言葉を交わした人のうち、ここにいた人の消息。訪ねたときにだけ分かる。 */
async function whoIsGone(daysPassed) {
  const lines = [];
  for (const [id, m] of Object.entries(G.met)) {
    if (m.place !== here() || G.sum.day - m.day < 300) continue;
    let p;
    try { p = await ask({ cmd: 'person', id: Number(id) }); } catch (e) { continue; }
    if (p.died) lines.push(`${m.date ? m.date.split(' ')[0] + 'に' : 'あの日'}言葉を交わした${m.label || given(m.name)}は、もういない。${p.died.date ? p.died.date.split(' ')[0] + 'に、' : ''}${p.died.age ? kan(p.died.age) + 'で' : ''}亡くなったという。`);
    else if (p.left) lines.push(`${m.label || given(m.name)}は、この土地を出ていった。`);
    else if (p.home && p.home.id === here() && daysPassed >= 360 * 5) lines.push(`${m.label || given(m.name)}は、${kan(p.age)}になっていた。`);
    G.met[id] = Object.assign({}, m, { day: G.sum.day, date: G.sum.date, label: p.label || m.label, gone: !!(p.died || p.left) });
    if (lines.length >= 5) break;
  }
  writeSave();
  return lines;
}

// ════════════════════════════════════════════════════════════════════ 旅

function openMap() {
  setShotQuiet();
  const svg = paintMap();
  openSheet('map', h('h2', { text: '地図' }), h('p', { class: 'sub', text: '行き先を選ぶ。道は歩いてたどる。' }), h('div', { class: 'map-wrap' }, svg), h('div', { id: 'map-pick' }));
}

function shortestPath(from, to) {
  const dist = new Map([[from, 0]]), prev = new Map(), done = new Set();
  for (;;) {
    let cur = null;
    for (const [id, d] of dist) if (!done.has(id) && (cur === null || d < dist.get(cur))) cur = id;
    if (cur === null) return null;
    if (cur === to) break;
    done.add(cur);
    for (const r of G.map.routes) {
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

function paintMap(picked) {
  const M = G.map, W = M.width || 1000, H = M.height || 1000;
  const tint = ['#8aa46f', '#b29a66', '#6f95ab', '#9a86ad'];
  const kids = [];
  kids.push(s('defs', null,
    s('filter', { id: 'wash', x: '-50%', y: '-50%', width: '200%', height: '200%' }, s('feTurbulence', { type: 'fractalNoise', baseFrequency: '0.012', numOctaves: '3', seed: '7', result: 'n' }), s('feDisplacementMap', { in: 'SourceGraphic', in2: 'n', scale: '60' }), s('feGaussianBlur', { stdDeviation: '28' })),
    s('filter', { id: 'paper' }, s('feTurbulence', { type: 'fractalNoise', baseFrequency: '0.9', numOctaves: '2', seed: '3' }), s('feColorMatrix', { values: '0 0 0 0 0.45  0 0 0 0 0.36  0 0 0 0 0.24  0 0 0 0.09 0' }), s('feComposite', { in2: 'SourceGraphic', operator: 'in' })),
    s('radialGradient', { id: 'vign', cx: '50%', cy: '50%', r: '70%' }, s('stop', { offset: '60%', 'stop-color': '#e9dcc0', 'stop-opacity': '0' }), s('stop', { offset: '100%', 'stop-color': '#7a6040', 'stop-opacity': '0.45' })),
  ));
  kids.push(s('rect', { x: -80, y: -80, width: W + 160, height: H + 160, fill: '#eadfc6' }));
  const wash = s('g', { filter: 'url(#wash)', opacity: '0.55' });
  for (const p of M.settlements) wash.append(s('circle', { cx: p.x, cy: p.y, r: p.kind === 'town' ? 170 : 120, fill: tint[p.realm % tint.length] }));
  kids.push(wash);
  // 地形の小さな印（山・丘・森・波）
  const glyphs = s('g', { class: 'glyphs' });
  for (const p of M.settlements) {
    const r = Painter && hashStr(String(p.id));
    for (let i = 0; i < 5; i++) {
      const a = ((r >> (i * 3)) % 628) / 100, d = 50 + ((r >> (i * 2)) % 40);
      const x = p.x + Math.cos(a + i) * d, y = p.y + Math.sin(a + i) * d * 0.8;
      if (p.terrain === 'mountain') glyphs.append(s('path', { d: `M${x - 22} ${y + 10} L${x - 4} ${y - 22} L${x + 6} ${y - 6} L${x + 12} ${y - 14} L${x + 26} ${y + 10}`, class: 'g-mtn' }), s('path', { d: `M${x - 4} ${y - 22} L${x + 2} ${y + 10}`, class: 'g-shade' }));
      else if (p.terrain === 'hill') glyphs.append(s('path', { d: `M${x - 24} ${y + 6} Q${x} ${y - 20} ${x + 24} ${y + 6}`, class: 'g-hill' }));
      else if (p.terrain === 'forest') glyphs.append(s('path', { d: `M${x} ${y - 16} l7 14 h-14 z M${x + 14} ${y - 10} l6 12 h-12 z M${x - 13} ${y - 8} l6 12 h-12 z`, class: 'g-tree' }));
      else if (p.terrain === 'coast') glyphs.append(s('path', { d: `M${x - 22} ${y} q6 -6 11 0 t11 0 t11 0 t11 0`, class: 'g-wave' }));
      else if (p.terrain === 'river') glyphs.append(s('path', { d: `M${x - 26} ${y - 4} q13 10 26 0 t26 0`, class: 'g-wave' }));
      else glyphs.append(s('path', { d: `M${x - 10} ${y} v-8 M${x - 3} ${y} v-11 M${x + 4} ${y} v-8 M${x + 11} ${y} v-10`, class: 'g-grass' }));
    }
  }
  kids.push(glyphs);
  const route = picked !== undefined && picked !== null ? shortestPath(here(), picked) : null;
  const chosen = new Set();
  if (route) { let at = here(); for (const n of route.path) { chosen.add(`${Math.min(at, n)}-${Math.max(at, n)}`); at = n; } }
  for (const r of M.routes) {
    const a = spot(r.a), b = spot(r.b);
    const mx = (a.x + b.x) / 2 + (a.y - b.y) * 0.08, my = (a.y + b.y) / 2 + (b.x - a.x) * 0.08;
    const on = chosen.has(`${Math.min(r.a, r.b)}-${Math.max(r.a, r.b)}`);
    kids.push(s('path', { d: `M${a.x} ${a.y} Q${mx} ${my} ${b.x} ${b.y}`, class: 'road' + (on ? ' on' : '') }));
  }
  const labels = placeLabels(M.settlements);
  for (const p of M.settlements) {
    const isHere = p.id === here();
    const g = s('g', { class: 'place' + (isHere ? ' here' : '') + (picked === p.id ? ' picked' : ''), 'data-spot': p.id, tabindex: '0', role: 'button' });
    if (isHere) g.append(s('circle', { cx: p.x, cy: p.y, r: 30, class: 'halo' }));
    if (p.kind === 'town') g.append(s('circle', { cx: p.x, cy: p.y, r: 13, class: 'mark town' }), s('circle', { cx: p.x, cy: p.y, r: 7, class: 'mark inner' }));
    else if (p.culture === 3) g.append(s('path', { d: `M${p.x} ${p.y - 13} l8 13 l-8 13 l-8 -13 z`, class: 'mark elf' }));
    else g.append(s('circle', { cx: p.x, cy: p.y, r: p.kind === 'village' ? 8 : 5.5, class: 'mark' }));
    const at = labels.get(p.id);
    const t = s('text', { x: at.x, y: at.y, 'text-anchor': at.anchor, class: p.kind === 'town' ? 'town' : '' });
    t.textContent = p.name;
    g.append(t);
    g.addEventListener('click', () => pickDest(p.id));
    g.addEventListener('keydown', (e) => { if (e.key === 'Enter') pickDest(p.id); });
    kids.push(g);
  }
  kids.push(s('rect', { x: -80, y: -80, width: W + 160, height: H + 160, fill: 'url(#vign)', 'pointer-events': 'none' }));
  kids.push(s('rect', { x: -80, y: -80, width: W + 160, height: H + 160, filter: 'url(#paper)', fill: '#000', 'pointer-events': 'none' }));
  return s('svg', { id: 'map', viewBox: `-60 -40 ${W + 120} ${H + 90}`, role: 'img', 'aria-label': '地図' }, kids);
}

/** 地名が重ならない置き場所を、町から順に決める（下・上・右・左の順に試す）。 */
function placeLabels(settlements) {
  const boxes = settlements.map((p) => ({ x0: p.x - 16, x1: p.x + 16, y0: p.y - 16, y1: p.y + 16 }));
  const out = new Map();
  const order = settlements.slice().sort((a, b) => (a.kind === 'town' ? 0 : 1) - (b.kind === 'town' ? 0 : 1) || a.id - b.id);
  for (const p of order) {
    const size = p.kind === 'town' ? 32 : 27;
    const w = p.name.length * size * 1.08, hg = size * 1.1;
    const tries = [
      { x: p.x, y: p.y + 40, anchor: 'middle', x0: p.x - w / 2, y0: p.y + 40 - hg },
      { x: p.x, y: p.y - 22, anchor: 'middle', x0: p.x - w / 2, y0: p.y - 22 - hg },
      { x: p.x + 22, y: p.y + 10, anchor: 'start', x0: p.x + 22, y0: p.y + 10 - hg },
      { x: p.x - 22, y: p.y + 10, anchor: 'end', x0: p.x - 22 - w, y0: p.y + 10 - hg },
    ].map((c) => ({ ...c, x1: c.x0 + w, y1: c.y0 + hg * 1.15 }));
    const cost = (c) => boxes.reduce((sum, b) => {
      const ox = Math.min(c.x1, b.x1) - Math.max(c.x0, b.x0), oy = Math.min(c.y1, b.y1) - Math.max(c.y0, b.y0);
      return sum + (ox > 0 && oy > 0 ? ox * oy : 0);
    }, 0) + (c.x0 < -55 || c.x1 > 1055 || c.y0 < -35 || c.y1 > 1045 ? 1e6 : 0);
    let best = tries[0];
    for (const c of tries) if (cost(c) < cost(best)) best = c;
    boxes.push(best);
    out.set(p.id, best);
  }
  return out;
}

function pickDest(id) {
  const wrap = $('.map-wrap');
  if (!wrap) return;
  wrap.replaceChildren(paintMap(id));
  const box = $('#map-pick');
  if (id === here()) { box.replaceChildren(para(`${G.scene.name}。いま、ここにいる。`, 'quiet')); return; }
  const sp = spot(id);
  const born = G.sum.player.born_in && G.sum.player.born_in.id === id;
  const kinThere = (G.sum.player.kin || []).filter((k) => k.alive && k.home === id).map((k) => `${k.role}の${given(k.name)}`);
  const info = para('', 'quiet');
  ask({ cmd: 'route', to: id }).then((route) => {
    const via = route.legs.slice(0, -1).map((l) => l.name);
    info.textContent = `ここから、歩いて${kan(route.days)}日ほど。${via.length ? via.join('、') + 'を通っていく。' : ''}`;
  }).catch(() => {});
  box.replaceChildren(
    h('p', { class: 'dest' }, h('span', { class: 'dest-name', text: sp.name }), h('span', { class: 'dest-realm', text: born ? '生まれた里' : realmOf(sp) })),
    info,
    kinThere.length ? para(`${kinThere.join('、')}がいる。`, 'quiet') : null,
    h('p', null, h('button', { type: 'button', class: 'primary', id: 'go', onclick: guard(() => travel(id)) }, '発つ')),
  );
}

async function travel(to) {
  leaveTalk();
  if (G.busy) return;
  G.busy = true;
  closeSheet();
  openVeil('road');
  const vi = $('#veil-inner');
  vi.replaceChildren(h('p', { class: 'v-date from', text: G.sum.date }));
  const lines = h('div', { class: 'v-news road' });
  vi.append(lines);
  const prevSeen = Object.assign({}, G.seen);
  G.seen[here()] = G.sum.day;
  let last;
  try {
    last = await act({ cmd: 'travel', to, route: true });
    const legs = last.legs || [{ road: last.road }];
    for (const leg of legs) for (const l of leg.road || []) { lines.append(h('p', { class: 'v-line', text: l })); await sleep(420); }
  } catch (e) { G.busy = false; closeVeil(); fail(e); return; }
  await refresh({ map: true });
  G.shot = 'approach'; G.arriving = true; G.castShot = null;
  await showPicture({ slow: true });
  vi.append(h('p', { class: 'v-date to', text: G.sum.date }));
  const away = prevSeen[to] !== undefined ? G.sum.day - prevSeen[to] : null;
  vi.append(h('p', { class: 'v-go' }, h('button', { type: 'button', class: 'primary', onclick: () => { closeVeil(); afterArrival({ away }); }, text: `${G.scene.name}に入る` })));
  G.busy = false;
}

/** 着いたとき（旅のあと、長い時のあと）：土地の様子、再会、語られていること。 */
async function afterArrival(opts) {
  G.seen[here()] = G.sum.day;
  writeSave();
  renderAll();
  const kids = [];
  if (opts && opts.away !== null && opts.away !== undefined && opts.away >= 360) {
    kids.push(para(`${kan(Math.round(opts.away / 360))}年ぶりの${G.scene.name}。`, 'lead'));
  }
  kids.push(...sceneProse(G.scene));
  // あなたの行いが、いまどう語られているか
  if (G.deeds.length && ((opts && (opts.away >= 360 || opts.passed >= 360)))) {
    try {
      const lore = await ask({ cmd: 'lore', limit: 80 });
      const mine = lore.entries.filter((e) => G.deeds.includes(e.event)).slice(0, 2);
      if (mine.length) {
        kids.push(h('p', { class: 'kicker', text: 'ここで、いま語られていること' }));
        for (const e of mine) kids.push(para(e.text, 'told'));
      }
    } catch (e) { /* 語られていなければ、それでよい */ }
  }
  if (opts && opts.away >= 360) {
    const gone = await whoIsGone(opts.away);
    if (gone.length) kids.push(para(gone.join(''), 'gone'));
  }
  passage(kids, 'scene');
  letThemCome();
}

// ════════════════════════════════════════════════════════════════════ 時の糸をほどく

/** 古いものの許しを使う：戻りたい朝を思い浮かべて、呼ぶ。どこにいても。 */
function callPower() {
  leaveTalk();
  const u = G.sum.player.unravel;
  if (!u) return;
  const today = G.sum.day;
  const backs = [1, 2, 3, 5, 7, 10, 15, 20, 30].filter((d) => today - d >= u.earliest && today - d <= u.latest);
  const kids = [
    h('p', { class: 'kicker', text: '時の糸をほどく' }),
    para(`${u.power || '古いもの'}は言った。戻りたい日を思い浮かべて、呼べ、と。`, 'quiet'),
  ];
  const box = h('div', { class: 'choices' });
  const days = h('div', { class: 'mornings' });
  for (const d of backs) {
    days.append(h('button', {
      type: 'button', class: 'morning', 'data-back': d,
      onclick: guard(() => { box.classList.add('spent'); days.classList.add('spent'); return unravel(d); }),
    }, d === 1 ? '昨日' : `${kan(d)}日前`));
  }
  kids.push(h('p', { class: 'mornings-lead', text: 'どの朝を思い浮かべる。' }), days);
  box.append(h('button', {
    type: 'button', class: 'choice pass-by', onclick: () => { box.classList.add('spent'); passage([h('p', { class: 'you' }, h('span', { class: 'you-tag', text: 'あなた' }), 'いまは、呼ばずにおく。')]); },
  }, h('span', { class: 'dash', text: '——' }), 'いまは、呼ばずにおく'));
  kids.push(box);
  passage(kids, 'cast');
}

/** ほどく：絵の中で日々が逆に巡り、その朝に戻る。カーネルは世界を最初から生み直してそこまでたどるので、時間がかかる。 */
async function unravel(daysBack) {
  if (G.busy) return;
  G.busy = true;
  const fromDate = G.sum.date;
  openVeil('unravel');
  const vi = $('#veil-inner');
  const marks = h('p', { class: 'v-unwind', 'aria-hidden': 'true' });
  vi.replaceChildren(h('p', { class: 'v-date from', text: fromDate }), marks);
  let done = false, r = null, err = null;
  const work = ask({ cmd: 'unravel', days_back: daysBack }).then((x) => { r = x; }, (e) => { err = e; }).finally(() => { done = true; });
  // 日が逆に巡る：夜→夕暮れ→昼→朝→（前の日の）夜……
  const BACK = ['night', 'dusk', 'day', 'dawn'];
  let i = BACK.indexOf((Stage.want && Stage.want.time) || 'day');
  if (i < 0) i = 0;
  let turned = 0;
  while (!done || turned < daysBack * 4) {
    i = (i + 1) % 4;
    turned++;
    if (BACK[i] === 'night') marks.append(h('i'));
    await showPicture({ override: { time: BACK[i], falling: null, weather: 'clear' }, slow: false });
    await sleep(done ? 180 : 420);
    if (turned > 400) break;
  }
  await work;
  if (err) { G.busy = false; closeVeil(); fail(err); return; }
  // 日誌はカーネルのものに揃える（読み込み直せば、同じ世界に戻る）
  G.journal = r.journal.slice();
  for (const [id, day] of Object.entries(G.deedDay)) if (day >= r.to_day) { G.deeds = G.deeds.filter((x) => String(x) !== id); delete G.deedDay[id]; }
  G.thought = null; G.talking = false; G.castShot = null;
  try { G.hash = (await ask({ cmd: 'state_hash' })).hash; } catch (e) { /* 保存は続ける */ }
  await refresh();
  G.shot = 'street'; G.arriving = false;
  writeSave();
  await showPicture({ slow: true });
  vi.append(h('p', { class: 'v-date to', text: r.date }));
  const list = h('div', { class: 'v-news' });
  vi.append(list);
  list.append(h('p', { class: 'v-line', text: undate(r.text) }));
  for (const m of (r.memories || []).slice(0, 3)) { await sleep(380); list.append(h('p', { class: 'v-line unlived-line', text: undate(m) })); }
  vi.append(h('p', { class: 'v-go' }, h('button', {
    type: 'button', class: 'primary', id: 'wake',
    onclick: () => {
      closeVeil();
      G.seen[here()] = G.sum.day;
      writeSave();
      renderAll();
      passage(sceneProse(G.scene, { lead: `${G.sum.date.split(' ').pop()}の朝。` }), 'scene');
    },
  }, '目を開ける')));
  G.busy = false;
}

// ════════════════════════════════════════════════════════════════════ 墓地・祠・覚え書き

async function walkGraves() {
  leaveTalk();
  G.arriving = false;
  G.castShot = null;
  G.shot = 'graveyard';
  showPicture();
  const gy = await ask({ cmd: 'graveyard', limit: 6 });
  const kids = [h('p', { class: 'kicker', text: `${G.scene.name}の墓地` })];
  const stones = h('div', { class: 'stones' });
  for (const gr of gy.graves) {
    stones.append(h('div', { class: 'stone' },
      h('p', { class: 'stone-name', text: gr.name }),
      h('p', { class: 'stone-years', text: gr.years }),
      h('p', { class: 'stone-epitaph', text: gr.epitaph })));
  }
  kids.push(stones);
  if (!gy.graves.length) kids.push(para('まだ、新しい墓はない。'));
  passage(kids, 'graves');
}

const ASKS = [['rain', '雨を'], ['harvest', '実りを'], ['warmth', '温みを'], ['healing', '癒しを'], ['ground', '大地の静まりを']];
function openPray() {
  leaveTalk();
  G.arriving = false; G.castShot = null; G.shot = 'shrine'; showPicture();
  openSheet('pray',
    h('h2', { text: G.scene.shrine }),
    h('p', { class: 'sub', text: '祠の前に立つ。何を願う。' }),
    h('div', { class: 'stays' }, ASKS.map(([k, t]) => h('button', { type: 'button', class: 'stay', 'data-ask': k, onclick: guard(() => pray(k, vigil.days)) }, `${t}願う`))),
    h('p', { class: 'study' }, h('span', { text: '通うのは、' }),
      h('select', { class: 'quiet-select', 'aria-label': '幾日', onchange: (e) => { vigil.days = Number(e.target.value); } },
        [[1, 'ひと朝'], [3, '三日'], [7, '七日'], [30, 'ひと月']].map(([d, t]) => h('option', { value: d, selected: d === vigil.days }, t))),
      h('span', { text: '。' })),
  );
}
const vigil = { days: 1 };
async function pray(k, days) {
  if (G.busy) return;
  G.busy = true;
  closeSheet();
  let r;
  try { r = await act(days > 1 ? { cmd: 'pray', ask: k, days } : { cmd: 'pray', ask: k }); } catch (e) { G.busy = false; fail(e); return; }
  await refresh();
  const kids = [para(undate(r.text))];
  if (r.offer) {
    kids.push(para(r.offer.words, 'told'));
    const box = h('div', { class: 'choices' },
      h('button', { type: 'button', class: 'choice gold', onclick: guard(async () => { box.classList.add('spent'); await act({ cmd: 'accept', index: r.offer.index }); await refresh(); passage([h('p', { class: 'you' }, h('span', { class: 'you-tag', text: 'あなた' }), '受ける')]); renderAll(); }) }, h('span', { class: 'dash', text: '——' }), '受ける'),
      h('button', { type: 'button', class: 'choice', onclick: () => { box.classList.add('spent'); passage([h('p', { class: 'you' }, h('span', { class: 'you-tag', text: 'あなた' }), '受けない')]); } }, h('span', { class: 'dash', text: '——' }), '受けない'));
    kids.push(box);
  }
  passage(kids, 'cast');
  renderAll();
  G.busy = false;
}

async function openNotebook() {
  const nb = await ask({ cmd: 'notebook', limit: 60, omniscient: G.dev });
  const ins = (G.magic.insights || []);
  const entries = nb.entries.map((e) => h('div', { class: 'note' + (e.kind === 'working' ? ' w' : '') },
    h('p', { class: 'note-date', text: e.date }),
    h('p', { class: 'note-text', text: undate(e.text) }),
    G.dev && e.truth ? h('p', { class: 'devline', text: `truth: ${e.truth}` }) : null));
  const unlived = (G.sum.player.unlived || []).slice().reverse();
  openSheet('notebook',
    h('h2', { text: '覚え書き' }),
    unlived.length ? h('div', { class: 'unlived' },
      h('p', { class: 'unlived-head', text: '起きなかった日々' }),
      unlived.map((u) => h('div', { class: 'unlived-course' },
        h('p', { class: 'unlived-span', text: `${kan(u.from - u.to)}日ぶん` }),
        (u.lines || []).slice(0, 12).map((l) => h('p', { class: 'unlived-line', text: undate(l) }))))) : null,
    ins.length ? h('div', { class: 'insights' }, ins.map((i) => para(i.text, 'insight'))) : null,
    entries.length ? h('div', { class: 'notes' }, entries) : para('まだ、何も書いていない。', 'quiet'),
  );
}

// ════════════════════════════════════════════════════════════════════ 幕（はじまり・時の移ろい・道中）

function openVeil(mode) {
  const v = $('#veil');
  v.className = 'on m-' + (mode || 'plain');
  document.body.classList.add('veiled');
  renderFigures();
  return v;
}
function closeVeil() {
  const v = $('#veil');
  v.className = 'off';
  document.body.classList.remove('veiled');
  $('#page').hidden = false;
  renderFigures();
}

async function line(box, text, cls, wait) {
  const el = h('p', { class: 'v-line ' + (cls || '') }, text);
  box.append(el);
  await sleep(wait === undefined ? 1100 : wait);
  return el;
}

/** はじまり：世界が生まれるあいだ、静かな幕。生まれたら、あなたが誰かを語る。 */
async function opening(seed) {
  openVeil('opening');
  const vi = $('#veil-inner');
  vi.replaceChildren(
    h('p', { class: 'title', text: 'うたかた' }),
    h('p', { class: 'v-line breathe', text: '世界を生んでいる。' }),
    G.canSave ? null : h('p', { class: 'v-line quiet forget', text: 'この窓では、旅のことは残らない。閉じれば、はじめからになる。' }),
  );
  G.seed = seed; G.journal = []; G.deeds = []; G.deedDay = {}; G.met = {}; G.seen = {};
  try {
    await ask({ cmd: 'new', seed });
    G.journal.push({ cmd: 'new', seed });
    await refresh({ map: true, grimoire: true });
    G.hash = (await ask({ cmd: 'state_hash' })).hash;
    writeSave();
  } catch (e) { fail(e); return; }
  // 絵を先に用意しておく（幕の向こうで）
  G.shot = 'approach'; G.arriving = true;
  await showPicture();
  await whoYouAre(vi, false);
}

async function whoYouAre(vi, resumed) {
  const pl = G.sum.player, per = G.persona;
  const sp = spot(here());
  vi.replaceChildren(h('p', { class: 'title small', text: 'うたかた' }));
  const box = h('div', { class: 'v-tell' });
  vi.append(box);
  let skip = false;
  const skipper = () => { skip = true; };
  $('#veil').addEventListener('click', skipper, { once: true });
  const say = async (t, cls, ms) => { box.append(h('p', { class: 'v-line ' + (cls || ''), text: t })); if (!skip) await sleep(ms || 1300); };
  if (!resumed) {
    await say('あなたはエルフ。', 'big', 1500);
    const born = pl.born_in ? pl.born_in.name : null;
    if (born) await say(`${born}に生まれ、${kan(pl.years)}年を生きてきた。`);
    const kinHome = pl.kin.filter((k) => k.alive);
    if (kinHome.length) {
      const fam = kinHome.filter((k) => k.role !== '幼なじみ').map((k) => `${k.role}の${given(k.name)}`);
      const friends = kinHome.filter((k) => k.role === '幼なじみ').map((k) => given(k.name));
      const parts = [];
      if (fam.length) parts.push(`里には、${fam.join('、')}がいる。`);
      if (friends.length) parts.push(`幼なじみの${friends.join('と')}も。`);
      await say(parts.join(''));
    }
    await say(`人の国を歩くとき、あなたは${per.label}と名乗っている。`);
    if (G.scene.self) await say(G.scene.self, 'quiet', 1400);
    const home = pl.born_in && pl.born_in.id === here();
    const verb = sp && (sp.terrain === 'mountain' || sp.terrain === 'hill') ? '登っている' : '歩いている';
    const when = `${G.sum.month_name}${kan(G.sum.day_of_month)}日の${SLOT_WORD[G.scene.slot] || ''}。`;
    await say(home ? `${when}あなたは、生まれた里にいる。` : `${when}${realmOf(sp)}の、${G.scene.name}へ続く道を${verb}。`, 'place', 1200);
  } else {
    await say(`${per.label}。エルフ。${kan(pl.years)}年を生きてきた。`);
    await say(`${G.sum.date}。${G.scene.name}にいる。`, 'place', 900);
  }
  $('#veil').removeEventListener('click', skipper);
  const kind = sp ? KIND_WORD[sp.kind] || '村' : '村';
  vi.append(h('p', { class: 'v-go' }, h('button', {
    type: 'button', class: 'primary', id: 'enter',
    onclick: () => { closeVeil(); arrive(); },
  }, resumed ? 'つづける' : `${kind}に入る`)));
}

function arrive() {
  G.seen[here()] = G.sum.day;
  writeSave();
  renderAll();
  passage(sceneProse(G.scene), 'scene');
  letThemCome();
}

// ── 再開：日誌を再生する
async function resume(save) {
  openVeil('opening');
  const vi = $('#veil-inner');
  const status = h('p', { class: 'v-line breathe', text: '世界を思い出している。' });
  vi.replaceChildren(h('p', { class: 'title', text: 'うたかた' }), status);
  G.seed = save.seed; G.deeds = save.deeds || []; G.deedDay = save.deedDay || {}; G.met = save.met || {}; G.seen = save.seen || {};
  const journal = save.journal || [];
  const changed = save.digest && G.digest && save.digest !== G.digest;
  let broke = null;
  G.journal = [];
  try {
    for (let i = 0; i < journal.length; i++) {
      const req = journal[i];
      if (req.cmd === 'unravel') status.textContent = '世界を思い出している。　ほどいた時の糸を、もう一度ほどいている。';
      try {
        const r = await ask(req);
        G.journal.push(req);
        if (r.date && (req.cmd === 'wait' || req.cmd === 'travel' || req.cmd === 'dwell' || req.cmd === 'unravel')) status.textContent = `世界を思い出している。　${r.date}`;
      } catch (e) {
        if (req.cmd === 'new') throw e;
        broke = { at: i, error: String(e.message || e) };
        break;
      }
    }
    await refresh({ map: true, grimoire: true });
    G.hash = (await ask({ cmd: 'state_hash' })).hash;
  } catch (e) { fail(e); return; }
  const same = !broke && save.hash && save.hash === G.hash;
  G.shot = 'approach'; G.arriving = false; G.shot = 'street';
  await showPicture();
  if (same || (!save.hash && !broke && !changed)) {
    writeSave();
    await whoYouAre(vi, true);
    return;
  }
  // 正直に伝える
  vi.replaceChildren(
    h('p', { class: 'title small', text: 'うたかた' }),
    h('p', { class: 'v-line', text: changed ? 'この世界の仕組みが、前に遊んだときから書き換えられている。' : '前に遊んだ世界を、そのままの形では思い出せなかった。' }),
    h('p', { class: 'v-line', text: broke
      ? `同じ番号から世界を生み直し、あなたのしたことを順にたどったが、${journal.length}のうち${broke.at}つ目で、同じことができなかった。`
      : '同じ番号から世界を生み直し、あなたのしたことを順にたどったが、行き着いた世界は前と同じではなかった。人の生き死にや、出会った人が違っているかもしれない。' }),
    h('p', { class: 'v-line quiet', text: `いま見えているのは、${G.sum.date}の${G.scene.name}。` }),
    G.dev && broke ? h('p', { class: 'devline', text: broke.error }) : null,
    h('p', { class: 'v-go' },
      h('button', { type: 'button', class: 'primary', onclick: () => { G.digest = G.digest; writeSave(); closeVeil(); arrive(); } }, '書き換えられた世界で、つづける'),
      h('button', { type: 'button', class: 'secondary', onclick: () => startFresh() }, '新しい世界で目を覚ます')),
  );
}

function startFresh() {
  const n = String(1 + (crypto.getRandomValues(new Uint32Array(1))[0] % 2000000000));
  $('#read').replaceChildren();
  Stage.key = null;
  opening(n);
}

function fail(e) {
  console.warn(e);
  G.busy = false;
  openVeil('opening');
  $('#veil-inner').replaceChildren(
    h('p', { class: 'title small', text: 'うたかた' }),
    h('p', { class: 'v-line', text: '世界を動かしているところで、つまずいた。' }),
    h('p', { class: 'v-line quiet', text: 'ページを読み込み直すと、最後に保存したところから再開する。' }),
    h('p', { class: 'devline', text: String((e && e.message) || e) }),
    h('p', { class: 'v-go' }, h('button', { type: 'button', class: 'primary', onclick: () => location.reload() }, '読み込み直す')),
  );
}

// ════════════════════════════════════════════════════════════════════ のぞき窓（作り手用。ふだんは隠れている）

async function renderDev() {
  const box = $('#dev');
  box.hidden = !G.dev;
  if (!G.dev || !G.sum) return;
  let mages = null;
  try { mages = await ask({ cmd: 'mages', omniscient: true }); } catch (e) { /* 無くてもよい */ }
  const m = G.magic;
  const o = m.omniscient || {};
  const rows = [
    `seed ${G.seed} · day ${G.sum.day} · journal ${G.journal.length} · hash ${G.hash}`,
    `kernel ${G.digest}`,
    `mana self ${m.mana.self}/${m.mana.max} · land ${m.mana.land}/${m.mana.land_base}`,
    mages && mages.omniscient ? `land fill ${mages.omniscient.land.fill} spring ${mages.omniscient.land.spring} class ${mages.omniscient.land.class}${mages.omniscient.power ? ` · power ${mages.omniscient.power.name} (${mages.omniscient.power.domain}, ${mages.omniscient.power.temper})` : ''}` : '',
    o.grasp ? 'grasp ' + o.grasp.map((g) => `${g.topic}:${g.level}`).join(' ') : '',
    o.theory_season !== undefined ? `theory season ${JSON.stringify(o.theory_season)} / actual ${JSON.stringify(o.actual_season)} · anomaly ${o.anomaly}` : '',
    'about you: ' + (G.scene.about_you || []).slice(0, 8).map((a) => `${given(a.name)} r${a.regard} a${a.awe} f${a.fear}${a.saw ? ' saw' : ''}`).join(' · '),
    G.lastAside ? 'last deed, omniscient: ' + G.lastAside : '',
    'shot ' + JSON.stringify(Stage.want && { set: Stage.want.set, shot: Stage.want.shot, season: Stage.want.season, time: Stage.want.time, weather: Stage.want.weather }),
  ].filter(Boolean);
  box.replaceChildren(h('p', { class: 'dev-head', text: 'のぞき窓（作り手用・` で閉じる）' }), ...rows.map((r) => h('p', { text: r })));
}

// ════════════════════════════════════════════════════════════════════ はじめる

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    if (!$('#fan').hidden) { $('#fan').hidden = true; return; }
    if (!$('#loom').hidden) closeLoom();
    else if (!$('#sheet').hidden) closeSheet();
  }
  if (e.key === '`' && !e.ctrlKey && !e.metaKey) {
    G.dev = !G.dev;
    if (G.sum) refresh().then(() => { renderDev(); });
  }
});
$('#loom-close').addEventListener('click', closeLoom);
$('#release').addEventListener('click', () => release());
$('#loom-veil').addEventListener('click', () => { if (!$('#fan').hidden) $('#fan').hidden = true; else closeLoom(); });
$('#loom-body').addEventListener('click', (e) => { if (!e.target.closest('.tok') && !e.target.closest('#fan')) $('#fan').hidden = true; });
$('#sheet-back').addEventListener('click', closeSheet);
let resizeTimer = 0;
window.addEventListener('resize', () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => { FX.size(); if (G.scene) { Stage.key = null; showPicture(); } }, 250);
});

(async function main() {
  FX.start();
  // 幕の向こうに、まず静かな空を
  const cv = h('canvas', { class: 'layer in' });
  cv.width = Math.round(innerWidth * (devicePixelRatio || 1)); cv.height = Math.round(innerHeight * (devicePixelRatio || 1));
  Painter.paint(cv, { shot: 'approach', season: 'summer', time: 'dusk', weather: 'clear', terrain: 'mountain', kind: 'village', households: 60, seed: 1 });
  $('#pic').append(cv);
  G.canSave = storageWorks();
  G.digest = await kernelDigest();
  const save = G.canSave ? readSave() : null;
  if (save && save.v === 1 && save.seed && Array.isArray(save.journal) && save.journal.length) await resume(save);
  else {
    const q = location.search.match(/[?&]seed=(\d+)/);
    await opening(q ? q[1] : String(1 + (crypto.getRandomValues(new Uint32Array(1))[0] % 2000000000)));
  }
})();
