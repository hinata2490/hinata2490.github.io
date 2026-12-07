/* UTAKATA — paint.js
 * One wide landscape of a place, painted from the state of the world, in the manner of
 * early-20th-century colour woodblock landscape prints: flat layered shapes, a few inks,
 * graded washes (bokashi), paper grain, small warm lights against a cool dusk.
 *
 *   const view = UtakataPaint.paint(canvas, params);   // paints at t = 0
 *   view.tick(seconds);                                 // later: animate rain, snow, smoke, lamps
 *
 * Plain browser JavaScript, no dependencies. Deterministic: same params => same picture at any
 * canvas size (everything is laid out in units of the canvas height).
 *
 * Layers: [back cache] sky .. village .. road .. near bank
 *         [live]       lamps, smoke, fire, lanterns, bonfire     (drawn by tick)
 *         [front cache] framing tree, traveller, procession, foreground grasses
 *         [live]       rain, snow, fireflies                     (drawn by tick)
 *         [grain cache] paper fibre, baren mottling, wood grain in the sky
 */
(function (root) {
  'use strict';

  var TAU = Math.PI * 2;
  function clamp(v, a, b) { return v < a ? a : v > b ? b : v; }
  function lerp(a, b, t) { return a + (b - a) * t; }
  function smooth(t) { t = clamp(t, 0, 1); return t * t * (3 - 2 * t); }

  // ------------------------------------------------------------------ randomness
  function hashStr(s) {
    var h = 2166136261 >>> 0;
    for (var i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
    return h >>> 0;
  }
  function mix32(a, b) {
    var h = Math.imul((a ^ 0x9e3779b9) >>> 0, 0x85ebca6b) ^ b;
    h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35);
    h = Math.imul(h ^ (h >>> 16), 0x27d4eb2f);
    return (h ^ (h >>> 15)) >>> 0;
  }
  function makeRng(seed, tag) {
    var s = mix32(seed >>> 0, hashStr(String(tag)));
    var f = function () {
      s = (s + 0x6D2B79F5) >>> 0;
      var t = s;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    f.range = function (a, b) { return a + (b - a) * f(); };
    f.int = function (a, b) { return Math.floor(a + (b - a + 1) * f()); };
    f.pick = function (arr) { return arr[Math.floor(f() * arr.length)]; };
    f.chance = function (p) { return f() < p; };
    f.gauss = function () { return (f() + f() + f() - 1.5) / 0.5; };
    return f;
  }
  function noise1(seed, tag) {
    var r = makeRng(seed, tag), T = new Float32Array(512);
    for (var i = 0; i < 512; i++) T[i] = r();
    return function (x) {
      var i = Math.floor(x), f = x - i, a = T[i & 511], b = T[(i + 1) & 511];
      return a + (b - a) * f * f * (3 - 2 * f);
    };
  }
  function fbm(n, x, oct) {
    var s = 0, a = 0.5, fr = 1, norm = 0;
    for (var o = 0; o < oct; o++) { s += a * n(x * fr + o * 31.7); norm += a; a *= 0.5; fr *= 2.03; }
    return s / norm;
  }
  function h2(ix, iy, s) {
    var h = (Math.imul(ix, 374761393) + Math.imul(iy, 668265263) + s) | 0;
    h = Math.imul(h ^ (h >>> 13), 1274126177);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
  }
  function vnoise2(x, y, s) {
    var ix = Math.floor(x), iy = Math.floor(y), fx = x - ix, fy = y - iy;
    fx = fx * fx * (3 - 2 * fx); fy = fy * fy * (3 - 2 * fy);
    var a = h2(ix, iy, s), b = h2(ix + 1, iy, s), c = h2(ix, iy + 1, s), d = h2(ix + 1, iy + 1, s);
    return lerp(lerp(a, b, fx), lerp(c, d, fx), fy);
  }

  // ------------------------------------------------------------------ colour
  function hex(h) { return [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)]; }
  function C(c) { return typeof c === 'string' ? hex(c) : c; }
  function mixc(a, b, t) { a = C(a); b = C(b); return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]; }
  function css(c, a) {
    c = C(c);
    var r = Math.round(clamp(c[0], 0, 255)), g = Math.round(clamp(c[1], 0, 255)), b = Math.round(clamp(c[2], 0, 255));
    return a == null ? 'rgb(' + r + ',' + g + ',' + b + ')' : 'rgba(' + r + ',' + g + ',' + b + ',' + a + ')';
  }
  function lum(c) { return 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]; }
  function desat(c, k) { var l = lum(c); return mixc(c, [l, l, l], k); }
  function satur(c, k) { var l = lum(c); return [c[0] + (c[0] - l) * k, c[1] + (c[1] - l) * k, c[2] + (c[2] - l) * k]; }

  // Sky inks per hour. top/mid/low = bokashi stops, haze = air at the horizon, dark = key-block ink,
  // tint = what the hour does to every land colour, light = lamp colour.
  var TIMES = {
    dawn:  { top: '#5f7594', mid: '#b8aebb', low: '#f1d3b3', haze: '#d9c9c3', sun: '#fbe6c4', dark: '#2f3753', tint: '#7d7f9e', tintK: 0.36, light: '#f6ad5e', glow: 0.35 },
    day:   { top: '#2f5d8c', mid: '#a7c0cc', low: '#ece6d3', haze: '#dfe1d6', sun: '#fff7e2', dark: '#1f3043', tint: '#f4eedd', tintK: 0.06, light: '#f2b866', glow: 0.0 },
    dusk:  { top: '#1f2547', mid: '#6d5378', low: '#ee9150', haze: '#8f7387', sun: '#e9603a', dark: '#141831', tint: '#2a2e58', tintK: 0.7, light: '#ffaa48', glow: 0.75 },
    night: { top: '#0b1029', mid: '#18214a', low: '#2f3d6b', haze: '#2a3561', sun: '#ece5cc', dark: '#070a1b', tint: '#121a40', tintK: 0.85, light: '#ffb04a', glow: 1.0 }
  };
  // Land inks per season, in daylight.
  var LANDS = {
    spring: { near: '#98b062', mid: '#7a9c66', far: '#7f98a6', tree: '#456f4c', tree2: '#6f9455', bloom: '#efc2c4', field: '#b8c789', thatch: '#8d7a5d', tile: '#5a6470', wood: '#5b4535', plaster: '#ebe2cd' },
    summer: { near: '#5c8a48', mid: '#457556', far: '#7095aa', tree: '#2b5440', tree2: '#4a7a46', bloom: '#e9cf63', field: '#79a24e', thatch: '#86745a', tile: '#56606c', wood: '#54402f', plaster: '#ebe2cd' },
    autumn: { near: '#bf9a55', mid: '#9b6b3e', far: '#8c8796', tree: '#5d4331', tree2: '#a0532f', bloom: '#c4412b', field: '#d6b058', thatch: '#7f6a50', tile: '#585f68', wood: '#553f2e', plaster: '#ece2cb' },
    winter: { near: '#ece8df', mid: '#d4d6d6', far: '#9eabbd', tree: '#2c3746', tree2: '#4a5260', bloom: '#ccd2d9', field: '#ebe7de', thatch: '#6f6352', tile: '#4e5662', wood: '#4a3a2e', plaster: '#e9e3d4' }
  };
  var WEATHER_SKY = {
    cloud: { top: '#77889a', mid: '#b4bcc0', low: '#d6d4cb', haze: '#c8cbc6', k: 0.6, desat: 0.2 },
    rain:  { top: '#55626f', mid: '#8b959c', low: '#b4b8b4', haze: '#a3aaa9', k: 0.88, desat: 0.4 },
    snow:  { top: '#8b96a3', mid: '#bcc2c8', low: '#d9dad8', haze: '#d3d6d8', k: 0.8, desat: 0.35 },
    mist:  { top: '#9aa6ae', mid: '#ccd0cc', low: '#e2e0d5', haze: '#dcdcd3', k: 0.6, desat: 0.3 },
    storm: { top: '#262d36', mid: '#4f5a60', low: '#a5a58f', haze: '#6f7672', k: 0.95, desat: 0.5 },
    drought: { top: '#9b9a83', mid: '#d6c79e', low: '#f0dcaa', haze: '#e6d3a6', k: 0.55, desat: 0.25 }
  };

  function buildInks(p) {
    var T = TIMES[p.time], L = LANDS[p.season], W = WEATHER_SKY[p.weather];
    var ink = {};
    ink.skyTop = hex(T.top); ink.skyMid = hex(T.mid); ink.skyLow = hex(T.low); ink.haze = hex(T.haze);
    ink.dark = hex(T.dark); ink.light = hex(T.light); ink.sun = hex(T.sun);
    var night = hex('#121834');
    var dim = { dawn: 0.2, day: 0, dusk: 0.5, night: 0.82 }[p.time];
    if (W) {
      var k = W.k * (p.time === 'dusk' ? 0.8 : 1);
      ink.skyTop = mixc(ink.skyTop, mixc(W.top, night, dim), k);
      ink.skyMid = mixc(ink.skyMid, mixc(W.mid, night, dim * 0.95), k);
      ink.skyLow = mixc(ink.skyLow, mixc(W.low, night, dim * (p.time === 'dusk' ? 0.55 : 0.85)), k * (p.time === 'dusk' ? 0.75 : 1));
      ink.haze = mixc(ink.haze, mixc(W.haze, night, dim * 0.9), k);
    }
    var tint = hex(T.tint), tk = T.tintK;
    var wd = W ? W.desat : 0;
    ink.land = function (c, snowy) {
      var x = mixc(C(c), tint, snowy ? tk * 0.62 : tk);
      if (tk > 0.5 && !snowy) { // dusk and night: keep each ink's value, move its hue toward the hour
        var v = lum(C(c)) / 255, hi = mixc(ink.skyMid, ink.haze, 0.5);
        var base = mixc(hex(T.dark), hi, clamp(v * (p.time === 'night' ? 0.92 : 1.05), 0, 1));
        x = mixc(base, C(c), p.time === 'night' ? 0.1 : 0.22);
      }
      if (wd) x = desat(x, wd);
      if (p.weather === 'drought' && !snowy) x = mixc(x, mixc('#c9b07a', tint, tk), 0.45);
      if (W && !snowy) x = mixc(x, ink.haze, W.k * 0.12);
      return x;
    };
    ink.near = ink.land(L.near, p.season === 'winter');
    ink.mid = ink.land(L.mid, p.season === 'winter');
    ink.far = ink.land(L.far);
    ink.tree = ink.land(L.tree);
    ink.tree2 = ink.land(L.tree2);
    ink.bloom = ink.land(L.bloom);
    ink.field = ink.land(L.field, p.season === 'winter');
    ink.thatch = ink.land(L.thatch);
    ink.tile = ink.land(L.tile);
    ink.wood = ink.land(L.wood);
    ink.plaster = ink.land(L.plaster, true);
    ink.snow = ink.land(p.time === 'night' ? '#e4eaf6' : '#f4f1ea', true);
    ink.snowShade = mixc(ink.snow, ink.land('#8f9fbf', true), 0.45);
    ink.road = ink.land(p.season === 'winter' ? '#c9c6bf' : '#ddcfa9', true);
    ink.paper = hex('#f3ead6');
    ink.water = mixc(ink.skyMid, ink.skyTop, 0.35);
    ink.aerial = { clear: 0.55, cloud: 0.62, rain: 0.78, snow: 0.8, mist: 0.95, storm: 0.7, drought: 0.7 }[p.weather];
    ink.atm = function (c, d) { return mixc(c, ink.haze, clamp(d * ink.aerial, 0, 1)); };
    ink.isDark = p.time === 'night' || p.time === 'dusk';
    return ink;
  }

  // ------------------------------------------------------------------ parameters
  var TERRAINS = ['plain', 'hill', 'forest', 'coast', 'river', 'mountain'];
  function normalise(q) {
    q = q || {};
    var p = {};
    p.seed = (q.seed | 0) >>> 0;
    p.terrain = TERRAINS.indexOf(q.terrain) >= 0 ? q.terrain : 'plain';
    p.kind = ['hamlet', 'village', 'town'].indexOf(q.kind) >= 0 ? q.kind : 'village';
    p.households = clamp(q.households == null ? ({ hamlet: 30, village: 90, town: 200 })[p.kind] : +q.households, 5, 400);
    p.season = ['spring', 'summer', 'autumn', 'winter'].indexOf(q.season) >= 0 ? q.season : 'autumn';
    p.month = clamp(q.month == null ? ({ spring: 3, summer: 6, autumn: 9, winter: 12 })[p.season] : q.month | 0, 1, 12);
    p.day = clamp(q.day == null ? 15 : q.day | 0, 1, 30);
    p.time = TIMES[q.time] ? q.time : 'day';
    p.weather = ['clear', 'cloud', 'rain', 'snow', 'mist', 'drought', 'storm'].indexOf(q.weather) >= 0 ? q.weather : 'clear';
    ['shortage', 'mourning', 'festival', 'fire', 'fireflies', 'harvest', 'star'].forEach(function (k) { p[k] = !!q[k]; });
    p.traveller = q.traveller !== false;
    return p;
  }

  // ------------------------------------------------------------------ composition (seed only)
  function makeRidge(seed, tag, A, o) {
    var n = noise1(seed, tag), step = 0.004, N = Math.ceil(A / step) + 2, ys = new Float32Array(N);
    for (var i = 0; i < N; i++) {
      var x = i * step, v = fbm(n, x * o.freq, o.oct || 4);
      if (o.sharp) v = Math.pow(v, 1.6);
      var y = o.base - o.amp * v;
      if (o.peaks) for (var k = 0; k < o.peaks.length; k++) {
        var pk = o.peaks[k], u = (x - pk.x) / (x < pk.x ? pk.wl : pk.wr);
        u = Math.abs(u);
        if (u < 1) y -= pk.h * Math.pow(1 - u, pk.p || 1.5) * (0.92 + 0.16 * n(x * 37 + 5));
      }
      if (o.rise) { var ru = Math.abs(x - o.rise.x) / o.rise.w; if (ru < 1) y -= o.rise.h * smooth(1 - ru); }
      ys[i] = y;
    }
    return { ys: ys, step: step, N: N, at: function (x) { var f = clamp(x / step, 0, N - 1.001), i = Math.floor(f); return lerp(ys[i], ys[i + 1], f - i); } };
  }

  function compose(p, A) {
    var seed = p.seed, r = makeRng(seed, 'comp'), t = p.terrain;
    var S = { A: A, p: p, seed: seed, terrain: t };
    S.side = r() < 0.5 ? -1 : 1;                                   // village on left (-1) or right (+1)
    S.vx = A * (S.side < 0 ? r.range(0.24, 0.36) : r.range(0.64, 0.76));
    S.yH = ({ plain: 0.6, hill: 0.55, forest: 0.56, coast: 0.6, river: 0.575, mountain: 0.6 })[t] + r.range(-0.02, 0.015);
    S.vy = S.yH + ({ plain: 0.085, hill: 0.075, forest: 0.08, coast: 0.075, river: 0.08, mountain: 0.07 })[t] + r.range(0, 0.02);
    S.fx = A * (S.side < 0 ? r.range(0.86, 0.95) : r.range(0.05, 0.14));   // framing tree, opposite side
    S.species = ({
      plain: ['pine', 'cherry', 'maple', 'pine'], hill: ['cherry', 'pine', 'maple'], forest: ['cedar'],
      coast: ['pine'], river: ['willow', 'willow', 'cherry', 'pine'], mountain: ['pine', 'cedar', 'maple']
    })[t];
    S.species = S.species[Math.floor(r() * S.species.length)];
    S.wind = r.range(0.4, 1) * (r() < 0.5 ? -1 : 1);
    S.sunX = A * (0.5 - S.side * r.range(0.08, 0.2));
    S.starX = A * 0.5 + 0.62; S.starY = 0.14;                      // the star: same place in every sky
    if (S.starX > A - 0.05) S.starX = A - 0.12;

    // far and middle ranges ---------------------------------------------------------
    var yH = S.yH, R = [];
    var peakX = A * (0.5 - S.side * r.range(0.04, 0.2));
    if (t === 'plain') {
      R.push({ d: 0.95, r: makeRidge(seed, 'far', A, { base: yH + 0.005, amp: 0.035, freq: 2.8, peaks: [{ x: peakX, h: 0.05, wl: 0.3, wr: 0.45 }] }) });
      R.push({ d: 0.7, grove: true, r: makeRidge(seed, 'mid', A, { base: yH + 0.012, amp: 0.016, freq: 9, oct: 3 }) });
    } else if (t === 'hill') {
      R.push({ d: 1, r: makeRidge(seed, 'far', A, { base: yH - 0.04, amp: 0.06, freq: 2.2 }) });
      R.push({ d: 0.72, grove: true, r: makeRidge(seed, 'mid', A, { base: yH + 0.01, amp: 0.1, freq: 1.5, rise: { x: S.vx, w: 0.5, h: 0.05 } }) });
      R.push({ d: 0.45, grove: true, r: makeRidge(seed, 'mid2', A, { base: yH + 0.03, amp: 0.05, freq: 1.2, rise: { x: S.fx, w: 0.6, h: 0.06 } }) });
    } else if (t === 'forest') {
      R.push({ d: 1, r: makeRidge(seed, 'far', A, { base: yH - 0.05, amp: 0.07, freq: 2 }) });
      R.push({ d: 0.7, cedar: 0.8, r: makeRidge(seed, 'mid', A, { base: yH + 0.005, amp: 0.08, freq: 1.7 }) });
      R.push({ d: 0.42, cedar: 1, r: makeRidge(seed, 'mid2', A, { base: yH + 0.04, amp: 0.05, freq: 1.3, rise: { x: S.fx, w: 0.55, h: 0.14 } }) });
    } else if (t === 'coast') {
      S.shore = { x0: A * (S.side < 0 ? r.range(0.5, 0.6) : r.range(0.4, 0.5)), x1: A * (S.side < 0 ? r.range(0.38, 0.5) : r.range(0.5, 0.62)) };
      R.push({ d: 0.95, land: true, r: makeRidge(seed, 'far', A, { base: yH, amp: 0.05, freq: 2.2, peaks: [{ x: S.vx - S.side * 0.1, h: 0.06, wl: 0.35, wr: 0.35 }] }) });
      R.push({ d: 0.65, land: true, grove: true, r: makeRidge(seed, 'mid', A, { base: yH + 0.012, amp: 0.05, freq: 1.8, rise: { x: S.vx + S.side * 0.25, w: 0.4, h: 0.05 } }) });
      S.island = { x: A * (0.5 - S.side * r.range(0.12, 0.3)), w: r.range(0.05, 0.12), h: r.range(0.012, 0.03) };
    } else if (t === 'river') {
      R.push({ d: 1, r: makeRidge(seed, 'far', A, { base: yH - 0.01, amp: 0.07, freq: 2.4, peaks: [{ x: peakX, h: 0.05, wl: 0.25, wr: 0.3 }] }) });
      R.push({ d: 0.68, grove: true, r: makeRidge(seed, 'mid', A, { base: yH + 0.01, amp: 0.06, freq: 1.6 }) });
      S.river = { x0: A * (0.5 + S.side * r.range(-0.05, 0.08)), x1: A * (0.5 - S.side * r.range(0.2, 0.34)), w: r.range(0.17, 0.24), m: r.range(0.03, 0.07) };
    } else { // mountain
      R.push({ d: 0.92, snowcap: true, r: makeRidge(seed, 'far', A, { base: yH - 0.02, amp: 0.05, freq: 2.2, peaks: [{ x: peakX, h: 0.34, wl: r.range(0.42, 0.6), wr: r.range(0.42, 0.6), p: 1.25 }] }) });
      R.push({ d: 0.62, cedar: 0.6, r: makeRidge(seed, 'mid', A, { base: yH + 0.01, amp: 0.13, freq: 1.4, sharp: true, rise: { x: S.fx, w: 0.5, h: 0.08 } }) });
      R.push({ d: 0.4, cedar: 1, r: makeRidge(seed, 'mid2', A, { base: yH + 0.035, amp: 0.05, freq: 1.2, rise: { x: S.vx + S.side * 0.35, w: 0.45, h: 0.08 } }) });
    }
    S.ranges = R;
    S.peakX = peakX;

    // foreground bank -----------------------------------------------------------------
    var bn = noise1(seed, 'bank');
    S.bank = function (x) {
      var y = 0.935 + 0.02 * (fbm(bn, x * 3, 3) - 0.5);
      var u = Math.abs(x - S.fx) / 0.26;
      if (u < 1) y -= 0.1 * smooth(1 - u);
      return y;
    };

    // water ---------------------------------------------------------------------------
    S.water = function (x, y) { return false; };
    if (S.shore) {
      var sh = S.shore, sn = noise1(seed, 'shore');
      S.shoreX = function (y) { var u = clamp((y - yH) / (1 - yH), 0, 1.2); return lerp(sh.x0, sh.x1, Math.pow(u, 0.7)) + 0.04 * (bn(u * 4 + 9) - 0.5) + 0.03 * (sn(u * 9) - 0.5) * u; };
      S.water = function (x, y) { return y > yH && (S.side < 0 ? x > S.shoreX(y) : x < S.shoreX(y)); };
    }
    if (S.river) {
      var rv = S.river;
      S.riverC = function (y) { var u = clamp((y - yH) / (1 - yH), 0, 1.3); return lerp(rv.x0, rv.x1, smooth(u * 0.9 + 0.05)) + Math.sin(u * 5 + seed % 7) * rv.m * u; };
      S.riverW = function (y) { var u = clamp((y - yH) / (1 - yH), 0, 1.3); return 0.004 + rv.w * Math.pow(u, 1.25); };
      S.water = function (x, y) { return y > yH && Math.abs(x - S.riverC(y)) < S.riverW(y); };
    }
    return S;
  }

  // village sites: a fixed ordered list per place, the village grows outward along it
  function makeSites(S) {
    var p = S.p, r = makeRng(S.seed, 'sites'), out = [], tries = 0;
    var scaleAt = function (y) { return 0.042 * (y - S.yH + 0.03) / (S.vy - S.yH + 0.03); };
    S.houseScale = scaleAt;
    var cand = [];
    for (var i = 0; i < 260; i++) {
      var gx = r.gauss(), gz = r.gauss();
      cand.push({ u: gx * 0.2, v: gz * 0.035, pri: Math.sqrt(gx * gx + gz * gz) + r() * 0.5, a: r(), b: r(), c: r(), d: r() });
    }
    cand.sort(function (a, b) { return a.pri - b.pri; });
    var nWant = ({ hamlet: clamp(Math.round(3 + p.households * 0.12), 4, 9), village: clamp(Math.round(7 + p.households * 0.09), 9, 22), town: clamp(Math.round(14 + p.households * 0.11), 20, 46) })[p.kind];
    var spread = ({ hamlet: 0.75, village: 1, town: 1.35 })[p.kind];
    for (var j = 0; j < cand.length && out.length < nWant + 8; j++) {
      var c = cand[j], y = S.vy + c.v * spread, x = S.vx + c.u * spread * (S.vy - S.yH + 0.05) / 0.12;
      if (y < S.yH + 0.02 || y > S.vy + 0.09) continue;
      var s = scaleAt(y);
      if (S.water(x, y + 0.004) || S.water(x - s * 1.5, y) || S.water(x + s * 1.5, y)) continue;
      if (x < 0.02 || x > S.A - 0.02) continue;
      var ok = true;
      for (var k = 0; k < out.length; k++) {
        var o = out[k];
        if (Math.abs(o.x - x) < s * 1.25 && Math.abs(o.y - y) < s * 0.5) { ok = false; break; }
      }
      if (!ok) continue;
      out.push({ x: x, y: y, s: s, a: c.a, b: c.b, c: c.c, d: c.d, idx: out.length });
    }
    // every fifth site is a tree among the houses
    var houses = [], trees = [];
    for (var m = 0; m < out.length; m++) {
      var st = out[m];
      if (m > 1 && st.a < 0.17) trees.push(st); else if (houses.length < nWant) houses.push(st);
    }
    S.houses = houses; S.vtrees = trees.slice(0, Math.ceil(houses.length / 3));
    // house design per site (fixed for the place)
    for (var h = 0; h < houses.length; h++) {
      var e = houses[h];
      var town = p.kind === 'town';
      e.type = e.b < (town ? 0.35 : 0.55) ? 'minka' : e.b < (town ? 0.78 : 0.86) ? 'gable' : 'kura';
      e.w = e.type === 'kura' ? lerp(0.7, 0.9, e.c) : lerp(1.0, 1.6, e.c);
      e.dpt = lerp(0.6, 0.9, e.d);
      e.hw = e.type === 'kura' ? 0.75 : lerp(0.32, 0.42, e.a);
      e.hr = e.type === 'minka' ? lerp(0.55, 0.75, e.d) : e.type === 'gable' ? lerp(0.32, 0.42, e.d) : 0.32;
      e.dir = (e.x < S.A / 2 ? 1 : -1) * (e.c < 0.85 ? 1 : -1);
    }
    if (p.kind === 'town') {
      S.tower = { x: S.vx + S.side * 0.03, y: S.vy - 0.02 };
      S.tower.s = scaleAt(S.tower.y) * 1.5;
    }
  }

  // ------------------------------------------------------------------ dressing (season, hour, weather, events)
  function dress(S) {
    var p = S.p, ink = S.ink, m = p.month;
    var dr = makeRng(S.seed ^ (p.month * 97 + p.day * 13), 'dress');
    S.snow = 0;
    if (p.season === 'winter') S.snow = m === 11 ? 0.55 : 1;
    if (p.season === 'spring' && m <= 1) S.snow = 0.45;
    if (p.weather === 'snow') S.snow = Math.max(S.snow, p.season === 'winter' ? 1 : 0.7);
    S.capSnow = S.snow > 0 || p.season === 'spring' || (p.season === 'autumn' && m >= 10) ? 1 : (p.season === 'summer' ? 0.25 : 0.5);
    S.flooded = (p.season === 'spring' && m >= 3) || (p.season === 'summer' && m <= 5);
    S.blossom = p.season === 'spring' && m >= 2 && m <= 4;
    S.bare = p.season === 'winter' || (p.season === 'spring' && m <= 1) || (p.season === 'autumn' && m >= 11);
    S.maple = p.season === 'autumn' && m >= 9 && m <= 10;
    S.gold = p.season === 'autumn' || (p.season === 'summer' && m >= 8);
    S.dark = p.time === 'night' || p.time === 'dusk';
    S.lean = p.weather === 'storm' ? 1 : 0;

    // clouds
    S.clouds = [];
    var cr = makeRng(S.seed, 'clouds' + p.day + p.weather + p.month);
    var nC = ({ clear: 3, cloud: 7, rain: 6, snow: 5, mist: 0, drought: 2, storm: 7 })[p.weather];
    if (p.time === 'night' && p.weather === 'clear') nC = 2;
    for (var i = 0; i < nC; i++) {
      var heavy = p.weather === 'cloud' || p.weather === 'rain' || p.weather === 'storm' || p.weather === 'snow';
      var y = heavy ? cr.range(0.05, S.yH - 0.12) : cr.range(0.08, S.yH - 0.16);
      S.clouds.push({ x: cr.range(-0.2, S.A), y: y, len: heavy ? cr.range(0.4, 1.0) : cr.range(0.25, 0.6), h: heavy ? cr.range(0.03, 0.07) : cr.range(0.012, 0.026), seed: cr() * 1e9 | 0 });
    }
    S.clouds.sort(function (a, b) { return a.y - b.y; });
    S.thunderhead = p.season === 'summer' && (p.weather === 'clear' || p.weather === 'cloud') && p.time !== 'night';
    // moon
    var phase = ((p.day - 1) / 29.5) % 1;
    S.moon = null;
    var illum = 0.5 - 0.5 * Math.cos(phase * TAU);
    if ((p.time === 'night' || (p.time === 'dusk' && illum > 0.6)) && illum > 0.08 && !(p.weather === 'rain' || p.weather === 'storm' || p.weather === 'snow')) {
      var mr = makeRng(S.seed, 'moon' + p.month + p.day);
      var mx = S.A * (S.side < 0 ? mr.range(0.5, 0.75) : mr.range(0.25, 0.5));
      if (Math.abs(mx - S.starX) < 0.15) mx -= 0.25;
      S.moon = { x: mx, y: mr.range(0.1, 0.22), r: 0.028, phase: phase, illum: illum };
    }
  }

  // ------------------------------------------------------------------ primitives
  function poly(g, pts) {
    g.beginPath(); g.moveTo(pts[0], pts[1]);
    for (var i = 2; i < pts.length; i += 2) g.lineTo(pts[i], pts[i + 1]);
    g.closePath();
  }
  function ridgePath(g, R, A, bottom) {
    g.beginPath(); g.moveTo(0, bottom);
    for (var i = 0; i < R.N; i++) g.lineTo(i * R.step, R.ys[i]);
    g.lineTo(A, bottom); g.closePath();
  }
  function ridgeTop(R) { var m = 9; for (var i = 0; i < R.N; i++) if (R.ys[i] < m) m = R.ys[i]; return m; }

  // a cedar / cryptomeria spire: tall, narrow, layered
  function spire(g, x, y, h, w, lean) {
    var tiers = Math.max(3, Math.round(h / w * 1.6)), dh = h / tiers;
    g.beginPath(); g.moveTo(x + lean * h, y - h);
    for (var k = 1; k <= tiers; k++) {
      var f = k / tiers, ww = w * (0.35 + 0.65 * f), yy = y - h + k * dh, lx = lean * h * (1 - f);
      g.lineTo(x + lx + ww * 0.5, yy - dh * 0.1);
      if (k < tiers) g.lineTo(x + lx + ww * 0.28, yy + dh * 0.05);
    }
    for (var k2 = tiers; k2 >= 1; k2--) {
      var f2 = k2 / tiers, ww2 = w * (0.35 + 0.65 * f2), yy2 = y - h + k2 * dh, lx2 = lean * h * (1 - f2);
      if (k2 < tiers) g.lineTo(x + lx2 - ww2 * 0.28, yy2 + dh * 0.05);
      g.lineTo(x + lx2 - ww2 * 0.5, yy2 - dh * 0.1);
    }
    g.closePath(); g.fill();
  }

  // a rounded broadleaf crown drawn as two blocks: a dark mass and a lighter upper block
  function crown(g, x, y, r, dark, light, rr, snowCol) {
    var lumps = [], n = 5 + (rr() * 4 | 0);
    for (var i = 0; i < n; i++) {
      var a = Math.PI * (1.05 + 0.9 * i / (n - 1)) + rr.range(-0.15, 0.15);
      var d = r * rr.range(0.35, 0.62);
      lumps.push([x + Math.cos(a) * d * 1.3, y + Math.sin(a) * d * 1.0, r * rr.range(0.28, 0.58)]);
    }
    lumps.push([x, y, r * 0.62]);
    g.save();
    g.beginPath(); g.rect(x - r * 2, y - r * 2, r * 4, r * 2 + r * 0.32); g.clip();
    g.fillStyle = css(dark);
    for (var j = 0; j < lumps.length; j++) { g.beginPath(); g.arc(lumps[j][0], lumps[j][1], lumps[j][2], 0, TAU); g.fill(); }
    if (light) {
      g.fillStyle = css(light);
      for (var k = 0; k < lumps.length; k++) {
        var L = lumps[k];
        if (L[1] > y + r * 0.1) continue;
        g.beginPath(); g.arc(L[0] - L[2] * 0.18, L[1] - L[2] * 0.22, L[2] * 0.72, 0, TAU); g.fill();
      }
    }
    if (snowCol) {
      g.fillStyle = css(snowCol);
      for (var s = 0; s < lumps.length; s++) {
        var M = lumps[s];
        g.beginPath(); g.ellipse(M[0], M[1] - M[2] * 0.55, M[2] * 0.82, M[2] * 0.42, 0, Math.PI, TAU); g.fill();
      }
    }
    g.restore();
  }

  function bareTree(g, x, y, h, col, rr, lw) {
    g.strokeStyle = css(col); g.lineCap = 'round';
    (function br(x0, y0, len, ang, w, depth) {
      var x1 = x0 + Math.sin(ang) * len, y1 = y0 - Math.cos(ang) * len;
      g.lineWidth = w; g.beginPath(); g.moveTo(x0, y0); g.lineTo(x1, y1); g.stroke();
      if (depth <= 0 || len < h * 0.05) return;
      var k = 2 + (rr() < 0.35 ? 1 : 0);
      for (var i = 0; i < k; i++) br(x1, y1, len * rr.range(0.58, 0.78), ang + rr.range(-0.75, 0.75), w * 0.62, depth - 1);
    })(x, y, h * 0.38, rr.range(-0.12, 0.12), lw, 5);
  }

  // ------------------------------------------------------------------ the back layer
  function drawSky(g, S) {
    var ink = S.ink, A = S.A, yH = S.yH, p = S.p;
    var gr = g.createLinearGradient(0, 0, 0, yH);
    gr.addColorStop(0, css(ink.skyTop));
    gr.addColorStop(p.time === 'day' ? 0.32 : 0.45, css(ink.skyMid));
    gr.addColorStop(1, css(ink.skyLow));
    g.fillStyle = gr; g.fillRect(0, 0, A, yH + 0.25);

    // stars
    var dark = p.time === 'night' || (p.time === 'dusk');
    var overcast = p.weather === 'rain' || p.weather === 'storm' || p.weather === 'snow' || p.weather === 'mist';
    if (p.time === 'night' && !overcast) {
      var sr = makeRng(S.seed, 'stars');
      for (var i = 0; i < 70 * A; i++) {
        var sx = sr() * A, sy = Math.pow(sr(), 1.4) * (yH - 0.1), a = sr.range(0.25, 0.75) * (1 - sy / yH);
        g.fillStyle = css('#f3ecd6', a); g.beginPath(); g.arc(sx, sy, sr.range(0.0009, 0.0021), 0, TAU); g.fill();
      }
    }
    // the star: one faint unfamiliar star, slightly too bright, always in the same place
    if (p.star && (dark || p.time === 'dawn') && p.weather !== 'storm' && p.weather !== 'rain') {
      var vis = p.time === 'night' ? 1 : p.time === 'dusk' ? 0.8 : 0.45;
      if (p.weather === 'cloud' || p.weather === 'snow' || p.weather === 'mist') vis *= 0.55;
      var x = S.starX, y = S.starY;
      var hg = g.createRadialGradient(x, y, 0, x, y, 0.045);
      hg.addColorStop(0, css('#cfeff0', 0.45 * vis)); hg.addColorStop(0.3, css('#cfeff0', 0.12 * vis)); hg.addColorStop(1, css('#cfeff0', 0));
      g.fillStyle = hg; g.beginPath(); g.arc(x, y, 0.045, 0, TAU); g.fill();
      g.strokeStyle = css('#eafcff', 0.7 * vis); g.lineWidth = 0.0016;
      g.beginPath(); g.moveTo(x - 0.018, y); g.lineTo(x + 0.018, y); g.moveTo(x, y - 0.026); g.lineTo(x, y + 0.026); g.stroke();
      g.lineWidth = 0.0009; g.beginPath(); g.moveTo(x - 0.007, y - 0.007); g.lineTo(x + 0.007, y + 0.007); g.moveTo(x + 0.007, y - 0.007); g.lineTo(x - 0.007, y + 0.007); g.stroke();
      g.fillStyle = css('#f6ffff', vis); g.beginPath(); g.arc(x, y, 0.0048, 0, TAU); g.fill();
    }
    // moon
    if (S.moon) {
      var M = S.moon;
      var mg = g.createRadialGradient(M.x, M.y, M.r, M.x, M.y, M.r * 5);
      mg.addColorStop(0, css('#efe7cc', (p.time === 'night' ? 0.2 : 0.04) * M.illum)); mg.addColorStop(1, css('#efe7cc', 0));
      g.fillStyle = mg; g.beginPath(); g.arc(M.x, M.y, M.r * 5, 0, TAU); g.fill();
      if (p.time === 'night') { g.fillStyle = css(mixc(ink.skyTop, ink.sun, 0.12)); g.beginPath(); g.arc(M.x, M.y, M.r, 0, TAU); g.fill(); }
      // lit part: drawn waxing, mirrored when waning
      var ph = M.phase, k = Math.cos(ph * TAU);
      g.save(); g.translate(M.x, M.y); if (ph > 0.5) g.scale(-1, 1);
      g.fillStyle = css(p.time === 'night' ? '#efe7cc' : mixc('#f4ead2', ink.skyMid, 0.3));
      g.beginPath(); g.moveTo(0, -M.r);
      g.arc(0, 0, M.r, -Math.PI / 2, Math.PI / 2, false);
      g.ellipse(0, 0, Math.max(0.0001, Math.abs(k) * M.r), M.r, 0, Math.PI / 2, -Math.PI / 2, k > 0);
      g.fill(); g.restore();
    }
    // sun
    if (p.time === 'dusk' && (p.weather === 'clear' || p.weather === 'cloud' || p.weather === 'drought')) {
      g.fillStyle = css(ink.sun); g.beginPath(); g.arc(S.sunX, yH - 0.045, 0.045, 0, TAU); g.fill();
    } else if (p.time === 'dawn' && (p.weather === 'clear' || p.weather === 'mist' || p.weather === 'drought')) {
      g.fillStyle = css(mixc(ink.sun, '#ffffff', 0.3), 0.9); g.beginPath(); g.arc(S.sunX, yH - 0.07, 0.035, 0, TAU); g.fill();
    } else if (p.weather === 'drought' && p.time === 'day') {
      var dg = g.createRadialGradient(S.sunX, 0.16, 0.02, S.sunX, 0.16, 0.22);
      dg.addColorStop(0, css('#fffaf0', 0.7)); dg.addColorStop(1, css('#fffaf0', 0));
      g.fillStyle = dg; g.fillRect(0, 0, A, yH);
      g.fillStyle = css('#fffcf4'); g.beginPath(); g.arc(S.sunX, 0.16, 0.035, 0, TAU); g.fill();
    }
    if (S.thunderhead) drawThunderhead(g, S);
    for (var c = 0; c < S.clouds.length; c++) drawCloud(g, S, S.clouds[c]);
  }

  function cloudCols(S, heavyness) {
    var ink = S.ink, p = S.p;
    var top, bot;
    if (p.time === 'dusk') { top = mixc(ink.skyMid, ink.skyLow, 0.55); bot = mixc(ink.skyMid, ink.skyTop, 0.3); }
    else if (p.time === 'night') { top = mixc(ink.skyMid, ink.sun, 0.12); bot = mixc(ink.skyTop, ink.skyMid, 0.5); }
    else if (p.time === 'dawn') { top = mixc(ink.skyLow, '#ffffff', 0.25); bot = mixc(ink.skyMid, ink.skyTop, 0.25); }
    else { top = mixc(ink.paper, '#ffffff', 0.4); bot = mixc(ink.skyMid, ink.paper, 0.45); }
    if (heavyness) { top = mixc(top, ink.skyMid, heavyness * 0.6); bot = mixc(bot, ink.skyTop, heavyness * 0.7); }
    return [top, bot];
  }
  function drawCloud(g, S, c) {
    var p = S.p, rr = makeRng(c.seed, 'cl');
    var heavy = (p.weather === 'rain' || p.weather === 'storm') ? 0.8 : p.weather === 'cloud' ? 0.35 : p.weather === 'snow' ? 0.3 : 0;
    var cols = cloudCols(S, heavy);
    var gr = g.createLinearGradient(0, c.y - c.h * 1.3, 0, c.y);
    gr.addColorStop(0, css(cols[0])); gr.addColorStop(1, css(cols[1]));
    g.save();
    g.beginPath(); g.rect(c.x - 0.2, c.y - c.h * 3, c.len + 0.4, c.h * 3); g.clip();
    g.fillStyle = gr;
    var x = c.x, end = c.x + c.len;
    while (x < end) {
      var u = (x - c.x) / c.len, env = Math.sin(Math.PI * clamp(u, 0, 1));
      var rad = c.h * (0.4 + 0.75 * env) * rr.range(0.7, 1.15);
      g.beginPath(); g.arc(x, c.y, rad, 0, TAU); g.fill();
      x += rad * rr.range(0.7, 1.2);
    }
    g.restore();
  }
  function drawThunderhead(g, S) {
    var ink = S.ink, rr = makeRng(S.seed, 'thunder'), x0 = S.A * (S.side < 0 ? 0.58 : 0.2), yb = S.yH - 0.01;
    var cols = cloudCols(S, 0), w = 0.26, H = 0.3;
    var blobs = [];
    // a tower of billows: rows narrowing upward, each lump a different size
    for (var row = 0; row < 7; row++) {
      var v = row / 6, rw = w * (1 - 0.55 * v) * (0.9 + 0.2 * rr()), cy = yb - v * H, cx = x0 + w / 2 + (rr() - 0.5) * 0.03 + v * 0.03;
      var n = 3 + ((1 - v) * 4 | 0);
      for (var k = 0; k < n; k++) blobs.push([cx - rw / 2 + rw * (k + 0.5) / n + rr.range(-0.01, 0.01), cy + rr.range(-0.01, 0.01), rw / n * rr.range(0.75, 1.05)]);
    }
    var gr = g.createLinearGradient(0, yb - H - 0.05, 0, yb);
    gr.addColorStop(0, css(cols[0])); gr.addColorStop(0.75, css(mixc(cols[0], cols[1], 0.35))); gr.addColorStop(1, css(cols[1]));
    g.save(); g.beginPath(); g.rect(0, 0, S.A, yb); g.clip();
    g.fillStyle = gr;
    blobs.forEach(function (b) { g.beginPath(); g.arc(b[0], b[1], b[2], 0, TAU); g.fill(); });
    // shadow side: a second block
    g.fillStyle = css(mixc(cols[1], ink.skyMid, 0.4), 0.5);
    blobs.forEach(function (b) { g.beginPath(); g.arc(b[0] + b[2] * 0.45, b[1] + b[2] * 0.35, b[2] * 0.7, 0, TAU); g.fill(); });
    g.restore();
  }
  function drawRanges(g, S) {
    var ink = S.ink, A = S.A, p = S.p;
    var landClip = S.shore ? function () { g.beginPath(); var sx = S.shoreX(S.yH) + S.side * 0.02; if (S.side < 0) g.rect(0, -1, sx, 3); else g.rect(sx, -1, A, 3); g.clip(); } : null;
    for (var i = 0; i < S.ranges.length; i++) {
      var L = S.ranges[i], R = L.r, d = L.d;
      var base = mixc(ink.mid, ink.far, smooth((d - 0.4) / 0.6));
      if (S.snow > 0.5 && d > 0.8) base = mixc(base, ink.snowShade, 0.35);
      var col = ink.atm(base, d * 0.75);
      if (S.dark) col = mixc(mixc(ink.dark, mixc(ink.skyMid, ink.haze, 0.5), 0.3 + 0.42 * d), base, 0.12);
      var top = ridgeTop(R), bottom = S.yH + 0.06;
      g.save();
      if (L.land && landClip) landClip();
      var gr = g.createLinearGradient(0, top, 0, S.yH + 0.01);
      gr.addColorStop(0, css(mixc(col, ink.dark, 0.08 * (1 - d) + 0.04)));
      gr.addColorStop(0.55, css(col));
      gr.addColorStop(1, css(mixc(col, ink.haze, 0.55)));
      g.fillStyle = gr;
      ridgePath(g, R, A, bottom); g.fill();
      if (L.snowcap) { drawMountainShade(g, S, R, d, col); drawSnowcap(g, S, R, d); }
      if (L.cedar || L.grove) drawRidgeTrees(g, S, L, col);
      g.restore();
      // a mist band at the foot of each range
      mistBand(g, S, S.yH + 0.004 - (1 - d) * 0.01, 0.03 + d * 0.02, (p.weather === 'mist' ? 0.85 : p.time === 'dawn' ? 0.6 : 0.35) * (0.6 + 0.4 * d));
    }
    if (S.island) {
      var I = S.island, ic = ink.atm(ink.far, 0.85);
      g.fillStyle = css(ic);
      g.beginPath(); g.moveTo(I.x - I.w, S.yH + 0.001);
      g.quadraticCurveTo(I.x - I.w * 0.3, S.yH - I.h * 1.6, I.x, S.yH - I.h);
      g.quadraticCurveTo(I.x + I.w * 0.4, S.yH - I.h * 0.4, I.x + I.w, S.yH + 0.001); g.fill();
    }
  }
  function drawMountainShade(g, S, R, d, col) {
    var ink = S.ink, top = ridgeTop(R), n = noise1(S.seed, 'shade'), pk = S.peakX, base = S.yH;
    g.save(); ridgePath(g, R, S.A, 2); g.clip();
    // the shadow flank: everything right of a wandering spur line from the summit
    g.fillStyle = css(mixc(col, ink.dark, S.dark ? 0.25 : 0.3));
    g.beginPath(); g.moveTo(pk, top - 0.01);
    for (var y = top; y <= base + 0.02; y += 0.004) {
      var u = (y - top) / (base - top);
      g.lineTo(pk + u * 0.06 + (n(u * 6) - 0.5) * 0.05 * u, y);
    }
    g.lineTo(S.A + 1, base + 0.02); g.lineTo(S.A + 1, top - 0.01); g.closePath(); g.fill();
    // gullies: fine strokes falling from the ridge
    g.strokeStyle = css(mixc(col, ink.dark, 0.4), 0.45); g.lineWidth = 0.0012;
    var rr = makeRng(S.seed, 'gully');
    for (var k = 0; k < 26; k++) {
      var x = pk + rr.range(-0.4, 0.4), y0 = R.at(x) + 0.004, len = rr.range(0.03, 0.12) * (1 - (y0 - top) / (base - top + 0.001));
      if (len <= 0.005) continue;
      g.beginPath(); g.moveTo(x, y0); g.quadraticCurveTo(x + (x - pk) * 0.08, y0 + len * 0.5, x + (x - pk) * 0.15, y0 + len); g.stroke();
    }
    g.restore();
  }
  function drawSnowcap(g, S, R, d) {
    var amt = S.capSnow; if (amt <= 0) return;
    var ink = S.ink, top = ridgeTop(R), n = noise1(S.seed, 'cap'), cap = 0.12 * amt + 0.02;
    g.save(); ridgePath(g, R, S.A, 2); g.clip();
    g.fillStyle = css(S.p.time === 'night' ? mixc(ink.snow, ink.skyMid, 0.45) : S.p.time === 'dusk' ? mixc(ink.snow, ink.skyLow, 0.4) : ink.atm(ink.snow, d * 0.45));
    g.beginPath(); g.moveTo(0, top - 0.01);
    for (var x = 0; x <= S.A + 0.004; x += 0.004) {
      var gully = Math.pow(Math.abs(Math.sin(x * 70 + n(x * 9) * 4)), 4) * 0.045 * amt;
      var y = top + cap * (0.75 + 0.5 * n(x * 14)) + gully;
      g.lineTo(x, y);
    }
    g.lineTo(S.A, top - 0.01); g.closePath(); g.fill();
    // shadowed flank
    var pk = S.peakX, n2 = noise1(S.seed, 'shade');
    g.fillStyle = css(mixc(ink.snowShade, ink.dark, S.dark ? 0.3 : 0.12), 0.75);
    g.beginPath(); g.moveTo(pk, top - 0.01);
    for (var yy = top; yy <= top + 0.2; yy += 0.004) { var u = (yy - top) / (S.yH - top); g.lineTo(pk + u * 0.06 + (n2(u * 6) - 0.5) * 0.05 * u, yy); }
    g.lineTo(S.A + 1, top + 0.2); g.lineTo(S.A + 1, top - 0.01); g.closePath(); g.fill();
    g.restore();
  }
  function drawRidgeTrees(g, S, L, col) {
    var R = L.r, rr = makeRng(S.seed, 'rt' + L.d), ink = S.ink, d = L.d;
    var treeCol = ink.atm(mixc(L.cedar ? ink.tree : ink.tree2, ink.dark, 0.1), d * 0.72);
    if (S.snow > 0.5) treeCol = ink.atm(mixc(ink.tree, ink.dark, 0.25), d * 0.65);
    g.fillStyle = css(treeCol);
    if (L.cedar) {
      var x = rr() * 0.01;
      while (x < S.A) {
        var y = R.at(x), h = (0.022 + 0.03 * rr()) * (1.25 - d * 0.6) * L.cedar;
        spire(g, x, y + h * 0.35, h, h * 0.32, S.lean * 0.05 * S.wind);
        x += h * rr.range(0.2, 0.42);
      }
      // the body of the forest below the spires
      g.beginPath(); g.moveTo(0, 2);
      for (var i = 0; i < R.N; i++) g.lineTo(i * R.step, R.ys[i] + 0.012 * (1.2 - d));
      g.lineTo(S.A, 2); g.closePath();
      var gr = g.createLinearGradient(0, ridgeTop(R), 0, S.yH + 0.03);
      gr.addColorStop(0, css(treeCol)); gr.addColorStop(1, css(mixc(treeCol, ink.haze, 0.45)));
      g.fillStyle = gr; g.fill();
      if (S.snow > 0.5) { // snow sitting on the forest
        g.fillStyle = css(ink.atm(ink.snowShade, d * 0.6), 0.7);
        var x2 = rr() * 0.01;
        while (x2 < S.A) { var y2 = R.at(x2) + rr.range(0.004, 0.03); g.fillRect(x2, y2, rr.range(0.004, 0.012), 0.0025); x2 += rr.range(0.004, 0.01); }
      }
    } else if (L.grove) {
      // clumps of broadleaf woods along the crest, sitting into the ridge
      var gx = rr.range(0, 0.1);
      while (gx < S.A) {
        var len = rr.range(0.05, 0.2), gap = rr.range(0.05, 0.25);
        for (var t = gx; t < gx + len; t += 0.008) {
          var r = rr.range(0.008, 0.016) * (1.3 - d * 0.6), y3 = R.at(t) + r * 0.6;
          if (S.bare) { bareTree(g, t, y3 + r, r * 2.4, mixc(treeCol, ink.dark, 0.1), rr, 0.0012); g.fillStyle = css(treeCol); }
          else { g.beginPath(); g.ellipse(t, y3, r * 1.2, r, 0, 0, TAU); g.fill(); }
        }
        gx += len + gap;
      }
    }
  }
  function mistBand(g, S, y, h, a) {
    if (a <= 0) return;
    var gr = g.createLinearGradient(0, y - h, 0, y + h * 0.6);
    gr.addColorStop(0, css(S.ink.haze, 0));
    gr.addColorStop(0.6, css(S.ink.haze, a));
    gr.addColorStop(1, css(S.ink.haze, a * 0.0));
    g.fillStyle = gr; g.fillRect(0, y - h, S.A, h * 1.6);
  }

  function drawGround(g, S) {
    var ink = S.ink, yH = S.yH, A = S.A;
    var far = mixc(ink.mid, ink.haze, 0.35), near = ink.near;
    var gr = g.createLinearGradient(0, yH, 0, 1);
    gr.addColorStop(0, css(far)); gr.addColorStop(0.35, css(mixc(far, near, 0.7))); gr.addColorStop(1, css(near));
    g.fillStyle = gr; g.fillRect(0, yH, A, 1 - yH + 0.01);
  }

  function fieldTones(S) {
    var ink = S.ink, p = S.p;
    if (S.snow > 0.8) return [ink.snow, mixc(ink.snow, ink.snowShade, 0.35), mixc(ink.snow, ink.snowShade, 0.15)];
    if (S.flooded && p.weather !== 'drought') return null;
    if (p.weather === 'drought') return [ink.land('#d8c08a'), ink.land('#c9ab70'), ink.land('#bfa880')];
    var sp = function (c, k) { return [c[0] * k, c[1] * k, c[2] * k]; };
    if (S.gold) return [ink.field, sp(mixc(ink.field, ink.mid, 0.3), 0.88), sp(mixc(ink.field, ink.near, 0.5), 1.06)];
    return [ink.field, sp(mixc(ink.field, ink.near, 0.55), 0.9), sp(mixc(ink.near, ink.tree2, 0.35), 0.95)];
  }
  function drawFields(g, S) {
    var ink = S.ink, p = S.p, rr = makeRng(S.seed, 'fields'), A = S.A;
    var y0 = S.vy + 0.03, y1 = 1.0, nr = 7;
    var tones = fieldTones(S);
    var vpx = S.vx + S.side * 0.15, vpy = S.yH - 0.3;
    var rows = [];
    for (var k = 0; k <= nr; k++) rows.push(y0 + (y1 - y0) * Math.pow(k / nr, 1.5) + (k > 0 && k < nr ? rr.range(-0.004, 0.004) : 0));
    var bund = tones ? mixc(tones[1], ink.dark, S.snow > 0.8 ? 0.25 : 0.22) : mixc(ink.near, ink.dark, 0.25);
    var xAt = function (b, y) { return vpx + (b - vpx) * (y - vpy) / (1 - vpy); };
    var segs = [];
    for (var r = 0; r < nr; r++) {
      var ya = rows[r], yb = rows[r + 1], nearness = (r + 0.5) / nr;
      // each strip is cut into a few irregular plots; cuts follow the perspective lines
      var cuts = [-0.8], n = 1 + (rr() * 3 | 0), last = -1;
      for (var c = 0; c < n; c++) cuts.push(rr.range(-0.2, A + 0.2));
      cuts.push(A + 0.8); cuts.sort(function (a, b) { return a - b; });
      for (var i = 0; i < cuts.length - 1; i++) {
        var col, ti;
        if (!tones) { // flooded paddies: each a mirror of the sky
          col = mixc(mixc(ink.skyLow, ink.skyMid, rr.range(0.0, 0.35)), ink.skyTop, 0.05 + 0.4 * nearness);
          if (rr() < 0.2) col = mixc(ink.near, ink.tree2, 0.3);
        } else { do { ti = rr() * tones.length | 0; } while (ti === last && tones.length > 1); last = ti; col = tones[ti]; }
        var b0 = cuts[i], b1 = cuts[i + 1];
        g.fillStyle = css(col);
        poly(g, [xAt(b0, ya), ya, xAt(b1, ya), ya, xAt(b1, yb), yb, xAt(b0, yb), yb]); g.fill();
        segs.push([b0, b1, ya, yb]);
        if (S.snow > 0.3 && S.snow <= 0.8) { // snowmelt: patches of old snow
          g.fillStyle = css(ink.snow, 0.95);
          for (var q = 0; q < 2; q++) {
            var cx = lerp(xAt(b0, ya), xAt(b1, yb), rr()), cy = lerp(ya, yb, rr.range(0.3, 0.7));
            g.beginPath(); g.ellipse(cx, cy, (yb - ya) * rr.range(2, 6), (yb - ya) * 0.32, 0, 0, TAU); g.fill();
          }
        }
      }
      // furrows / rows of plants: fine horizontal lines inside the strip, only on the near strips
      if (r >= 3 && !S.flooded && S.snow <= 0.8 && !S.dark) {
        g.strokeStyle = css(mixc(tones ? tones[0] : ink.near, ink.dark, 0.12), 0.35); g.lineWidth = 0.0007 + 0.0008 * nearness;
        var nf = 3 + r;
        g.beginPath();
        for (var fq = 1; fq < nf; fq++) { var fy = lerp(ya, yb, fq / nf); g.moveTo(-0.1, fy); g.lineTo(A + 0.1, fy); }
        g.stroke();
      }
    }
    // bunds: the key-block lines between paddies
    g.strokeStyle = css(bund, 0.75); g.lineCap = 'round';
    for (var r2 = 1; r2 < nr; r2++) { g.lineWidth = 0.0007 + 0.002 * r2 / nr; g.beginPath(); g.moveTo(-0.1, rows[r2]); g.lineTo(A + 0.1, rows[r2]); g.stroke(); }
    for (var sI = 0; sI < segs.length; sI++) {
      var sg = segs[sI]; if (sg[0] < -0.5) continue;
      g.lineWidth = 0.0007 + 0.002 * (sg[2] - y0) / (y1 - y0);
      g.beginPath(); g.moveTo(xAt(sg[0], sg[2]), sg[2]); g.lineTo(xAt(sg[0], sg[3]), sg[3]); g.stroke();
    }
    S.fieldRows = rows; S.fieldX = xAt;
    if (p.weather === 'drought') {
      g.strokeStyle = css(mixc(tones[1], ink.dark, 0.35), 0.6); g.lineWidth = 0.0009;
      for (var cI = 0; cI < 70; cI++) {
        var cx2 = rr() * A, cy2 = lerp(y0, y1, Math.pow(rr(), 0.6)), sc = 0.012 * (cy2 - S.yH) / 0.3;
        g.beginPath(); g.moveTo(cx2, cy2);
        for (var q2 = 0; q2 < 4; q2++) { cx2 += rr.range(-sc, sc); cy2 += rr.range(-sc, sc) * 0.3; g.lineTo(cx2, cy2); }
        g.stroke();
      }
    }
    if (!S.flooded) drawMirrors(g, S, rows);
    if (p.harvest) drawHarvest(g, S, rows, xAt, null, rr);
    drawHedgerows(g, S, rows);
  }
  // lines of trees along field edges: they break the plane and carry the eye in depth
  // lines of trees along field edges, drawn as one continuous belt with a broken crest
  function drawHedgerows(g, S, rows) {
    var ink = S.ink, rr = makeRng(S.seed, 'hedge'), A = S.A;
    var lines = [{ r: 1 + (rr() * 2 | 0), from: rr.range(-0.05, 0.2), len: rr.range(0.3, 0.5) }, { r: 3 + (rr() * 2 | 0), from: rr.range(0.5, 0.75), len: rr.range(0.15, 0.3) }];
    for (var i = 0; i < lines.length; i++) {
      var L = lines[i], y = rows[L.r], s = S.houseScale(y);
      var depth = clamp(1 - (y - S.yH) / 0.3, 0, 1) * 0.4;
      var dc = ink.atm(mixc(ink.tree, ink.dark, S.dark ? 0.35 : 0.22), depth);
      var lc = ink.atm(S.maple ? mixc(ink.bloom, ink.tree, 0.5) : mixc(ink.tree2, ink.tree, 0.3), depth);
      if (S.dark) lc = mixc(lc, dc, 0.55);
      if (S.snow > 0.5) lc = ink.atm(ink.snow, depth);
      var x0 = (S.side < 0 ? A * (1 - L.from - L.len) : A * L.from), x1 = x0 + A * L.len;
      // the belt: many small crowns shoulder to shoulder, flat underneath
      var blobs = [], hr = makeRng(S.seed, 'hb' + i);
      var bare = S.bare;
      var bdc = dc; if (bare && S.snow > 0.5) { dc = mixc(ink.atm(ink.snowShade, depth), bdc, 0.35); }
      for (var x = x0; x <= x1; x += s * hr.range(0.3, 0.55)) {
        var u = (x - x0) / (x1 - x0), env = 0.55 + 0.45 * Math.sin(Math.PI * u);
        if (S.water(x, y) || (Math.abs(x - S.vx) < 0.1 && i === 0)) continue;
        var rb = s * hr.range(0.3, 0.62) * env * (bare ? 0.45 : 1);
        if (bare && hr() < 0.3) { var br = makeRng(S.seed, 'hbt' + Math.round(x * 1000)); bareTree(g, x, y, s * br.range(1.8, 3.4), bdc, br, s * 0.08); }
        blobs.push([x, y - rb * hr.range(0.3, 1.1), rb]);
      }
      g.save(); g.beginPath(); g.rect(x0 - 1, -1, x1 - x0 + 2, y + 1 + s * 0.04); g.clip();
      g.fillStyle = css(dc);
      blobs.forEach(function (b) { g.beginPath(); g.ellipse(b[0], b[1], b[2] * 1.15, b[2], 0, 0, TAU); g.fill(); g.fillRect(b[0] - b[2], b[1], b[2] * 2, y - b[1] + s * 0.05); });
      g.fillStyle = css(lc);
      blobs.forEach(function (b) { g.beginPath(); g.ellipse(b[0] - b[2] * 0.2, b[1] - b[2] * (S.snow > 0.5 ? 0.45 : 0.3), b[2] * 0.8, b[2] * (S.snow > 0.5 ? 0.45 : 0.6), 0, Math.PI * (S.snow > 0.5 ? 1 : 0), TAU); g.fill(); });
      g.fillStyle = css(dc);
      blobs.forEach(function (b) { g.fillRect(b[0] - b[2] * 0.9, b[1] + b[2] * 0.35, b[2] * 1.8, y - b[1]); });
      g.restore();
      // a few taller trees standing out of the belt
      var tr = makeRng(S.seed, 'tall' + i);
      for (var t = 0, nt = tr.int(0, 2); t < nt; t++) {
        var tx = lerp(x0, x1, tr.range(0.1, 0.9)); if (S.water(tx, y) || Math.abs(tx - S.vx) < 0.1) continue;
        g.fillStyle = css(dc);
        if (S.bare && tr() < 0.5) bareTree(g, tx, y, s * 3, dc, tr, s * 0.1);
        else spire(g, tx, y, s * tr.range(2.2, 3.2), s * 0.7, 0);
      }
    }
  }
  // a ditch or a pond strip in the fields catches the sky
  function drawMirrors(g, S, rows) {
    var ink = S.ink, p = S.p, rr = makeRng(S.seed, 'mirror'), A = S.A;
    if (p.weather === 'drought') return;
    var ice = S.snow > 0.8;
    for (var i = 0; i < 2; i++) {
      var r = 1 + i * 3 + (rr() * 2 | 0); if (r >= rows.length - 1) continue;
      var y = lerp(rows[r], rows[r + 1], rr.range(0.35, 0.6)), th = (rows[r + 1] - rows[r]) * rr.range(0.16, 0.26);
      var x0 = rr.range(-0.1, A * 0.5), x1 = x0 + rr.range(0.25, 0.6) * A;
      var col = ice ? mixc(ink.skyMid, ink.snow, 0.4) : mixc(mixc(ink.skyLow, ink.skyMid, 0.3 + 0.25 * i), ink.haze, 0.3);
      var n = noise1(S.seed, 'mir' + i), top = [], bot = [];
      for (var x = x0; x <= x1; x += 0.01) {
        var u = (x - x0) / (x1 - x0), env = Math.pow(Math.sin(Math.PI * u), 0.35);
        top.push(x, y - th * 0.5 * env * (0.6 + 0.8 * n(x * 20))); bot.push(x, y + th * 0.5 * env * (0.6 + 0.8 * n(x * 20 + 50)));
      }
      var pts = top.slice(); for (var k = bot.length - 2; k >= 0; k -= 2) pts.push(bot[k], bot[k + 1]);
      g.fillStyle = css(col); poly(g, pts); g.fill();
      g.strokeStyle = css(mixc(ink.near, ink.dark, 0.4), 0.7); g.lineWidth = th * 0.18;
      g.beginPath(); for (var q = 0; q < bot.length; q += 2) g.lineTo(bot[q], bot[q + 1] + th * 0.05); g.stroke();
    }
  }
  function drawHarvest(g, S, rows, xAt, bottoms, rr) {
    var ink = S.ink, A = S.A;
    var straw = S.snow > 0.8 ? mixc(ink.field, ink.thatch, 0.5) : ink.land('#c9a04e');
    var shade = mixc(straw, ink.dark, 0.4);
    // drying racks on the far rows, stooks on the near ones
    for (var r = 0; r < rows.length - 1; r++) {
      var y = rows[r + 1] - (rows[r + 1] - rows[r]) * 0.35, s = S.houseScale(y) * 0.45;
      if (r < 2) {
        var x0 = rr() * A * 0.6, x1 = x0 + rr.range(0.15, 0.4);
        g.fillStyle = css(shade); g.fillRect(x0, y - s * 0.9, x1 - x0, s * 0.55);
        g.fillStyle = css(straw); g.fillRect(x0, y - s * 0.9, x1 - x0, s * 0.25);
        g.strokeStyle = css(ink.dark); g.lineWidth = s * 0.08;
        for (var px = x0; px <= x1; px += s * 2.5) { g.beginPath(); g.moveTo(px, y - s); g.lineTo(px, y); g.stroke(); }
        continue;
      }
      for (var x = rr() * s * 4; x < A; x += s * rr.range(2.2, 3.4)) {
        if (S.water(x, y) || rr() < 0.25) continue;
        g.fillStyle = css(straw);
        poly(g, [x - s * 0.45, y, x, y - s * 1.15, x + s * 0.45, y]); g.fill();
        g.fillStyle = css(shade);
        poly(g, [x, y - s * 1.15, x + s * 0.45, y, x + s * 0.12, y]); g.fill();
      }
    }
  }

  function drawWater(g, S) {
    var ink = S.ink, p = S.p, A = S.A, yH = S.yH;
    if (!S.shore && !S.river) return;
    g.save();
    g.beginPath();
    var step = 0.005, y;
    if (S.shore) {
      var edge = S.side < 0 ? A + 0.1 : -0.1;
      g.moveTo(edge, yH);
      for (y = yH; y <= 1.02; y += step) g.lineTo(S.shoreX(y), y);
      g.lineTo(edge, 1.02);
    } else {
      for (y = yH; y <= 1.05; y += step) g.lineTo(S.riverC(y) - S.riverW(y), y);
      for (y = 1.05; y >= yH; y -= step) g.lineTo(S.riverC(y) + S.riverW(y), y);
    }
    g.closePath();
    // the bank edge: a thin dark line under the water body reads as the near bank
    g.save(); g.translate(0, 0.003); g.fillStyle = css(mixc(ink.near, ink.dark, 0.45)); g.fill(); g.restore();
    g.clip();
    var top = mixc(ink.skyLow, ink.haze, 0.15), deep = S.dark ? mixc(ink.skyMid, ink.skyTop, 0.35) : mixc(mixc(ink.skyTop, ink.water, 0.5), ink.dark, 0.1);
    var gr = g.createLinearGradient(0, yH, 0, 1);
    gr.addColorStop(0, css(top)); gr.addColorStop(0.45, css(mixc(top, deep, 0.6))); gr.addColorStop(1, css(deep));
    g.fillStyle = gr; g.fillRect(0, yH - 0.01, A, 1.1 - yH);
    // horizontal ripple lines — bokashi water with a few cut lines
    var rr = makeRng(S.seed, 'ripples'), line = mixc(top, '#ffffff', S.dark ? 0.05 : 0.35);
    g.strokeStyle = css(line, 0.55); g.lineCap = 'round';
    for (var i = 0; i < 120; i++) {
      var yy = yH + Math.pow(rr(), 1.6) * (1 - yH), s = (yy - yH) / (1 - yH);
      var xx = rr() * A, len = (0.01 + 0.06 * s) * rr.range(0.5, 1.4);
      g.lineWidth = 0.0006 + 0.0018 * s;
      g.beginPath(); g.moveTo(xx, yy); g.lineTo(xx + len, yy); g.stroke();
    }
    if (p.weather === 'storm' && S.shore) {
      g.fillStyle = css(mixc(ink.haze, '#ffffff', 0.3), 0.8);
      for (var w = 0; w < 60; w++) {
        var wy = yH + Math.pow(rr(), 1.3) * (1 - yH), ws = 0.008 + 0.04 * (wy - yH), wx = rr() * A;
        g.beginPath(); g.moveTo(wx, wy); g.quadraticCurveTo(wx + ws * 0.5, wy - ws * 0.5, wx + ws, wy); g.quadraticCurveTo(wx + ws * 0.5, wy - ws * 0.15, wx, wy); g.fill();
      }
    }
    // the moon's path on the water
    if (S.moon) {
      g.fillStyle = css('#efe7cc', 0.45);
      for (var m = 0; m < 26; m++) {
        var my = yH + 0.005 + m * m * 0.0006, mw = 0.004 + m * 0.0016;
        if (!S.water(S.moon.x, my)) continue;
        for (var mq = 0; mq < 3; mq++) g.fillRect(S.moon.x - mw * rr.range(0.2, 0.7) + rr.range(-0.006, 0.006), my + mq * 0.002 * (1 + m * 0.1), mw * rr.range(0.3, 0.9), 0.0008 + m * 0.00008);
      }
    }
    // the sun's path at dusk
    if (p.time === 'dusk' && (p.weather === 'clear' || p.weather === 'cloud')) {
      g.fillStyle = css(mixc(ink.sun, ink.skyLow, 0.5), 0.5);
      for (var m2 = 0; m2 < 22; m2++) {
        var sy = yH + 0.004 + m2 * m2 * 0.0007, sw = 0.01 + m2 * 0.002;
        if (!S.water(S.sunX, sy)) continue;
        for (var sq = 0; sq < 3; sq++) g.fillRect(S.sunX - sw * rr.range(0.2, 0.7) + rr.range(-0.008, 0.008), sy + sq * 0.002 * (1 + m2 * 0.1), sw * rr.range(0.3, 0.9), 0.0008 + m2 * 0.00009);
      }
    }
    g.restore();
    if (S.shore) {
      // a sandy strip along the shore
      g.strokeStyle = css(mixc(ink.road, ink.paper, 0.3)); g.lineWidth = 0.004;
      g.beginPath(); for (y = yH + 0.004; y <= 1.02; y += step) g.lineTo(S.shoreX(y) - S.side * 0.003 * (1 + (y - yH) * 6), y); g.stroke();
      drawBoats(g, S);
    }
    if (S.river) { drawBridge(g, S); drawBoats(g, S); }
  }
  function drawBoats(g, S) {
    var ink = S.ink, rr = makeRng(S.seed, 'boats'), n = S.shore ? 3 : 1;
    for (var i = 0; i < n; i++) {
      var y = S.yH + rr.range(0.008, S.shore ? 0.12 : 0.18), x;
      if (S.river) x = S.riverC(y) + rr.range(-0.4, 0.4) * S.riverW(y);
      else x = S.shoreX(y) - S.side * rr.range(0.06, 0.5);
      if (!S.water(x, y)) continue;
      var s = 0.05 * (y - S.yH + 0.02) / 0.2, hull = ink.atm(ink.dark, (1 - (y - S.yH) / 0.4) * 0.5);
      g.fillStyle = css(hull);
      poly(g, [x - s * 0.5, y - s * 0.08, x + s * 0.5, y - s * 0.1, x + s * 0.38, y, x - s * 0.42, y]); g.fill();
      if (S.shore) {
        g.fillStyle = css(ink.atm(mixc(ink.paper, ink.skyLow, 0.3), 0.3));
        poly(g, [x - s * 0.05, y - s * 0.12, x + s * 0.05, y - s * 0.95, x + s * 0.36, y - s * 0.12]); g.fill();
        g.strokeStyle = css(hull); g.lineWidth = s * 0.03; g.beginPath(); g.moveTo(x, y - s * 0.1); g.lineTo(x + s * 0.02, y - s); g.stroke();
      } else { // a ferryman with a pole
        g.fillRect(x - s * 0.04, y - s * 0.4, s * 0.08, s * 0.3);
        poly(g, [x - s * 0.12, y - s * 0.38, x + s * 0.12, y - s * 0.38, x, y - s * 0.48]); g.fill();
        g.strokeStyle = css(hull); g.lineWidth = s * 0.02; g.beginPath(); g.moveTo(x - s * 0.3, y + s * 0.05); g.lineTo(x + s * 0.2, y - s * 0.7); g.stroke();
      }
    }
  }
  function drawBridge(g, S) {
    var ink = S.ink, y = S.vy + 0.055, c = S.riverC(y), w = S.riverW(y) + 0.015;
    var s = S.houseScale(y), col = mixc(ink.wood, ink.dark, 0.3);
    var arch = s * 0.9;
    g.strokeStyle = css(col); g.lineWidth = s * 0.16;
    g.beginPath(); g.moveTo(c - w, y); g.quadraticCurveTo(c, y - arch * 2, c + w, y); g.stroke();
    g.lineWidth = s * 0.07;
    g.beginPath(); g.moveTo(c - w, y - s * 0.35); g.quadraticCurveTo(c, y - arch * 2 - s * 0.35, c + w, y - s * 0.35); g.stroke();
    for (var i = 0; i <= 10; i++) {
      var u = i / 10, x = lerp(c - w, c + w, u), yy = y + (1 - Math.pow(2 * u - 1, 2)) * -arch;
      g.beginPath(); g.moveTo(x, yy); g.lineTo(x, yy - s * 0.35); g.stroke();
    }
    // piers
    g.lineWidth = s * 0.1;
    for (var j = 1; j < 4; j++) { var px = lerp(c - w, c + w, j / 4), py = y + (1 - Math.pow(2 * j / 4 - 1, 2)) * -arch; g.beginPath(); g.moveTo(px, py); g.lineTo(px, y + s * 0.15); g.stroke(); }
    S.bridge = { x: c, y: y, w: w };
  }

  // ------------------------------------------------------------------ houses
  function houseInks(S, depth) {
    var ink = S.ink, d = depth;
    var snowy = S.snow > 0.5;
    var o = {
      wood: ink.atm(ink.wood, d), plaster: ink.atm(ink.plaster, d * 0.8), thatch: ink.atm(ink.thatch, d), tile: ink.atm(ink.tile, d),
      dark: ink.atm(ink.dark, d * 0.7), snow: ink.atm(ink.snow, d * 0.4), snowShade: ink.atm(ink.snowShade, d * 0.5), snowy: snowy
    };
    return o;
  }
  // a house in a shallow oblique view. local units: front width w, depth dpt, wall hw, roof hr
  function drawHouse(g, S, h, hk, lights) {
    var s = h.s, w = h.w, d = h.dpt, hw = h.hw, hr = h.hr, ox = 0.55 * d, oy = -0.3 * d, e = 0.13;
    g.save(); g.translate(h.x - h.dir * (w + ox) * s * 0.5, h.y); g.scale(h.dir * s, s);
    var wallF, wallS, roofF, roofS, ridge;
    var kura = h.type === 'kura';
    wallF = kura ? hk.plaster : h.b < 0.3 ? mixc(hk.wood, hk.plaster, 0.25) : hk.wood;
    wallS = mixc(wallF, hk.dark, 0.38);
    roofF = h.type === 'minka' ? hk.thatch : hk.tile;
    roofS = mixc(roofF, hk.dark, 0.35);
    ridge = mixc(roofF, hk.dark, 0.6);
    if (hk.snowy) { roofF = hk.snow; roofS = hk.snowShade; ridge = hk.snow; }
    if (h.burnt) { roofF = mixc(roofF, hk.dark, 0.5); }
    // walls
    g.fillStyle = css(wallF); g.fillRect(0, -hw, w, hw);
    g.fillStyle = css(wallS); poly(g, [w, 0, w + ox, oy, w + ox, oy - hw, w, -hw]); g.fill();
    if (kura) { // dark skirt with a band
      g.fillStyle = css(mixc(hk.dark, wallF, 0.2)); g.fillRect(0, -hw * 0.28, w, hw * 0.28);
      g.fillStyle = css(mixc(hk.dark, wallS, 0.2)); poly(g, [w, 0, w + ox, oy, w + ox, oy - hw * 0.28, w, -hw * 0.28]); g.fill();
      g.fillStyle = css(hk.dark); g.fillRect(w * 0.42, -hw * 0.75, w * 0.16, hw * 0.16);
    } else {
      // openings: a dark doorway and the paper screens beside it
      g.fillStyle = css(mixc(hk.dark, wallF, 0.15)); g.fillRect(w * (0.15 + 0.4 * h.c), -hw * 0.78, w * 0.16, hw * 0.78);
    }
    // under-eave shadow
    g.fillStyle = css(hk.dark, 0.35); g.fillRect(0, -hw, w, hw * 0.2);
    poly(g, [w, -hw, w + ox, oy - hw, w + ox, oy - hw * 0.8, w, -hw * 0.8]); g.fill();
    var ey = -hw + 0.04, ry = oy / 2 - hw - hr;
    if (h.type === 'minka') {
      var inset = w * 0.16;
      var FL = [-e, ey], FR = [w + e, ey], BR = [w + ox + e * 0.8, oy + ey - e * 0.2], RL = [ox / 2 + inset, ry], RR = [w + ox / 2 - inset * 0.6, ry];
      g.fillStyle = css(roofF); poly(g, [FL[0], FL[1], FR[0], FR[1], RR[0], RR[1], RL[0], RL[1]]); g.fill();
      g.fillStyle = css(roofS); poly(g, [FR[0], FR[1], BR[0], BR[1], RR[0], RR[1]]); g.fill();
      // thatch combing: a few fine strokes
      if (!hk.snowy) {
        g.strokeStyle = css(mixc(roofF, hk.dark, 0.25), 0.6); g.lineWidth = 0.025;
        for (var k = 1; k < 9; k++) { var u = k / 9; g.beginPath(); g.moveTo(lerp(FL[0], FR[0], u), FL[1] - 0.03); g.lineTo(lerp(RL[0], RR[0], u), RL[1] + 0.1); g.stroke(); }
      } else {
        g.fillStyle = css(hk.dark, 0.5); g.fillRect(-e, ey - 0.01, w + 2 * e, 0.05); // eave line under the snow
        g.fillStyle = css(roofF); g.beginPath(); g.ellipse(w / 2, ey - 0.02, w / 2 + e, 0.05, 0, 0, Math.PI); g.fill();
      }
      g.strokeStyle = css(ridge); g.lineWidth = 0.09; g.lineCap = 'butt';
      g.beginPath(); g.moveTo(RL[0] - 0.04, RL[1]); g.lineTo(RR[0] + 0.04, RR[1]); g.stroke();
      // smoke hole gable
      g.fillStyle = css(hk.dark); poly(g, [RR[0] - 0.05, RR[1] + 0.12, RR[0] + 0.1, RR[1] + 0.12, RR[0] + 0.02, RR[1] - 0.02]); g.fill();
      h.smokeAt = [RR[0], RR[1]];
    } else {
      var lift = 0.06;
      var GL = [-e, ey], GR = [w + e * 0.4, ey], RLg = [ox / 2 - e, ry], RRg = [w + ox / 2 + e * 0.4, ry];
      // gable end (wall colour) on the side
      g.fillStyle = css(kura ? wallS : mixc(wallS, hk.dark, 0.1)); poly(g, [w, -hw, w + ox, oy - hw, w + ox / 2, ry + 0.05]); g.fill();
      g.fillStyle = css(roofF);
      g.beginPath(); g.moveTo(GL[0], GL[1] - lift); g.quadraticCurveTo(w / 2, GL[1] + 0.02, GR[0], GR[1] - lift * 0.3);
      g.lineTo(RRg[0], RRg[1]); g.lineTo(RLg[0], RLg[1]); g.closePath(); g.fill();
      // barge board
      g.strokeStyle = css(roofS); g.lineWidth = 0.07;
      g.beginPath(); g.moveTo(RRg[0], RRg[1]); g.lineTo(w + ox + e * 0.6, oy + ey + 0.02); g.stroke();
      g.strokeStyle = css(ridge); g.lineWidth = 0.07;
      g.beginPath(); g.moveTo(RLg[0] - 0.05, RLg[1] - 0.02); g.lineTo(RRg[0] + 0.03, RRg[1]); g.stroke();
      if (!hk.snowy) { // tile courses
        g.strokeStyle = css(roofS, 0.5); g.lineWidth = 0.02;
        for (var k2 = 1; k2 < 4; k2++) { var v = k2 / 4; g.beginPath(); g.moveTo(lerp(GL[0], RLg[0], v), lerp(GL[1], RLg[1], v)); g.lineTo(lerp(GR[0], RRg[0], v), lerp(GR[1], RRg[1], v)); g.stroke(); }
      } else {
        g.fillStyle = css(hk.dark, 0.5); g.fillRect(-e, ey - 0.02, w + e * 1.4, 0.04);
      }
      h.smokeAt = [w * 0.3, ry];
    }
    g.restore();
    // lamp positions in screen units (shoji panels on the front wall)
    if (lights && h.type !== 'kura') {
      var lx0 = h.x - h.dir * (w + ox) * s * 0.5, wx1 = w * (0.5 + 0.2 * h.d), ww = w * 0.22;
      var xA = lx0 + h.dir * wx1 * s, xB = lx0 + h.dir * (wx1 + ww) * s;
      lights.push({ x: Math.min(xA, xB), y: h.y - hw * s * 0.72, w: Math.abs(xB - xA), h: hw * s * 0.5, s: s, ph: h.a * 100, a: h.b });
    }
    var sm = h.smokeAt;
    h.smoke = [h.x - h.dir * (w + ox) * s * 0.5 + h.dir * sm[0] * s, h.y + sm[1] * s];
    h.top = h.y + (oy / 2 - hw - hr) * s;
  }

  function drawTower(g, S, T, hk, lights) {
    var s = T.s, x = T.x, y = T.y;
    var wall = hk.plaster, side = mixc(wall, hk.dark, 0.38), roof = hk.snowy ? hk.snow : hk.tile, roofD = hk.snowy ? hk.snowShade : mixc(hk.tile, hk.dark, 0.35);
    var tiers = 3, bw = 1.4, by = y;
    g.save(); g.translate(x, y); g.scale(s, s);
    for (var i = 0; i < tiers; i++) {
      var w = bw * (1 - i * 0.2), h = i === 0 ? 1.3 : 0.75, y0 = (i === 0 ? 0 : -1.3 - (i - 1) * 0.95 - 0.2);
      g.fillStyle = css(wall); g.fillRect(-w / 2, y0 - h, w, h);
      g.fillStyle = css(side); g.fillRect(w / 2 - w * 0.22, y0 - h, w * 0.22, h);
      if (i === 0) { g.fillStyle = css(hk.dark); g.fillRect(-0.15, -0.55, 0.3, 0.55); }
      var ew = w * 0.5 + 0.38, ry = y0 - h;
      g.fillStyle = css(roof);
      g.beginPath(); g.moveTo(-ew, ry + 0.06); g.quadraticCurveTo(0, ry - 0.05, ew, ry + 0.06);
      g.lineTo(w * 0.32, ry - 0.28); g.lineTo(-w * 0.32, ry - 0.28); g.closePath(); g.fill();
      g.fillStyle = css(roofD); g.beginPath(); g.moveTo(ew, ry + 0.06); g.lineTo(w * 0.32, ry - 0.28); g.lineTo(w * 0.15, ry - 0.28); g.lineTo(ew * 0.75, ry + 0.06); g.fill();
      if (lights && i === 1) lights.push({ x: x - 0.12 * s, y: y + (y0 - h * 0.7) * s, w: 0.24 * s, h: h * 0.35 * s, s: s, ph: 7, a: 0 });
    }
    g.strokeStyle = css(hk.dark); g.lineWidth = 0.06;
    g.beginPath(); g.moveTo(0, -1.3 - 0.95 * 2 - 0.2 - 0.28); g.lineTo(0, -1.3 - 0.95 * 2 - 0.2 - 0.75); g.stroke();
    g.restore();
  }

  function drawTownWall(g, S, hk) {
    var hs = S.houses, minX = 9, maxX = -9, maxY = 0;
    for (var i = 0; i < hs.length; i++) { minX = Math.min(minX, hs[i].x); maxX = Math.max(maxX, hs[i].x); maxY = Math.max(maxY, hs[i].y); }
    var y0 = maxY + 0.01, s = S.houseScale(y0), h = s * 0.8;
    var x0 = minX - s * 0.6, x1 = maxX + s * 0.8, tilt = -S.side * 0.012;   // the wall recedes a little toward the far side
    var yAt = function (x) { return y0 + tilt * (x - (x0 + x1) / 2) / (x1 - x0); };
    var gate = clamp(S.roadEnd ? S.roadEnd[0] : (x0 + x1) / 2, x0 + s * 2, x1 - s * 2), gw = s * 0.9;
    var plaster = hk.plaster, stone = mixc(hk.dark, hk.plaster, 0.35), cap = hk.snowy ? hk.snow : hk.tile;
    function run(a, b) {
      poly(g, [a, yAt(a), b, yAt(b), b, yAt(b) - h, a, yAt(a) - h]); g.fillStyle = css(plaster); g.fill();
      poly(g, [a, yAt(a), b, yAt(b), b, yAt(b) - h * 0.4, a, yAt(a) - h * 0.4]); g.fillStyle = css(stone); g.fill();
      poly(g, [a - s * 0.12, yAt(a) - h - s * 0.02, b + s * 0.12, yAt(b) - h - s * 0.02, b + s * 0.05, yAt(b) - h - s * 0.22, a - s * 0.05, yAt(a) - h - s * 0.22]); g.fillStyle = css(cap); g.fill();
      g.fillStyle = css(hk.dark, 0.45); poly(g, [a, yAt(a) - h, b, yAt(b) - h, b, yAt(b) - h + s * 0.06, a, yAt(a) - h + s * 0.06]); g.fill();
    }
    run(x0, gate - gw); run(gate + gw, x1);
    // corner turrets
    [x0, x1].forEach(function (x) {
      var y = yAt(x), tw = s * 0.9, th = h * 2.1;
      g.fillStyle = css(stone); g.fillRect(x - tw / 2, y - th * 0.45, tw, th * 0.45);
      g.fillStyle = css(plaster); g.fillRect(x - tw / 2, y - th, tw, th * 0.55);
      g.fillStyle = css(hk.dark); g.fillRect(x - tw * 0.12, y - th * 0.85, tw * 0.24, th * 0.15);
      g.fillStyle = css(cap); poly(g, [x - tw * 0.85, y - th + s * 0.05, x + tw * 0.85, y - th + s * 0.05, x + tw * 0.35, y - th - s * 0.45, x - tw * 0.35, y - th - s * 0.45]); g.fill();
    });
    // the gate: two posts and a roof
    var gy = yAt(gate);
    g.fillStyle = css(hk.dark); g.fillRect(gate - gw, gy - h * 1.9, s * 0.14, h * 1.9); g.fillRect(gate + gw - s * 0.14, gy - h * 1.9, s * 0.14, h * 1.9);
    g.fillRect(gate - gw, gy - h * 1.75, gw * 2, s * 0.1);
    g.fillStyle = css(cap); poly(g, [gate - gw * 1.45, gy - h * 1.85, gate + gw * 1.45, gy - h * 1.85, gate + gw * 0.9, gy - h * 2.5, gate - gw * 0.9, gy - h * 2.5]); g.fill();
  }

  // villages sit in a grove: a dark mass behind the roofs makes them read
  function drawVillageGrove(g, S) {
    var ink = S.ink, rr = makeRng(S.seed, 'vgrove'), hs = S.houses;
    var minX = 9, maxX = -9, minY = 9;
    for (var i = 0; i < hs.length; i++) { minX = Math.min(minX, hs[i].x); maxX = Math.max(maxX, hs[i].x); minY = Math.min(minY, hs[i].y); }
    var cedar = S.terrain === 'forest' || S.terrain === 'mountain' || rr() < 0.35;
    var dc = ink.atm(mixc(ink.tree, ink.dark, 0.3), 0.18), lc = ink.atm(mixc(ink.tree, ink.tree2, 0.45), 0.18);
    var snowy = S.snow > 0.5;
    var x0 = minX - 0.08, x1 = maxX + 0.08, s0 = S.houseScale(minY);
    for (var x = x0; x < x1; x += s0 * rr.range(0.35, 0.7)) {
      var u = (x - x0) / (x1 - x0), env = Math.pow(Math.sin(Math.PI * u), 0.6);
      var y = minY + rr.range(-0.006, 0.01), h = s0 * rr.range(1.6, 3.2) * (0.35 + 0.65 * env);
      if (S.water(x, y)) continue;
      var tr = makeRng(S.seed, 'vg' + Math.round(x * 1000));
      if (cedar && rr() < 0.75) {
        g.fillStyle = css(dc); spire(g, x, y, h * 1.3, h * 0.34, 0);
        if (snowy) { g.fillStyle = css(ink.atm(ink.snow, 0.2), 0.85); for (var k = 0; k < 3; k++) { var yy = y - h * (0.3 + k * 0.28); g.fillRect(x - h * 0.12 * (1.2 - k * 0.3), yy, h * 0.18 * (1.2 - k * 0.3), h * 0.035); } }
      } else if (S.bare) {
        bareTree(g, x, y, h * 1.2, dc, tr, s0 * 0.08);
      } else {
        crown(g, x, y - h * 0.45, h * 0.5, dc, lc, tr, snowy ? ink.atm(ink.snow, 0.2) : null);
      }
    }
  }

  function drawVillage(g, S) {
    var ink = S.ink, p = S.p, rr = makeRng(S.seed, 'vtrees');
    drawVillageGrove(g, S);
    var items = [];
    S.houses.forEach(function (h) { items.push({ y: h.y, h: h }); });
    S.vtrees.forEach(function (t) { items.push({ y: t.y - 0.004, t: t }); });
    if (S.tower) items.push({ y: S.tower.y, tower: S.tower });
    items.sort(function (a, b) { return a.y - b.y; });
    S.lights = []; S.smokes = [];
    var fireIdx = p.fire ? Math.floor(makeRng(S.seed, 'fire')() * Math.min(S.houses.length, 6)) : -1;
    var litP = { dawn: 0.25, day: 0, dusk: 0.6, night: 0.75 }[p.time] * (p.shortage ? 0.25 : 1);
    var smokeP = (p.time === 'night' ? 0.12 : 0.2) * (p.shortage ? 0.5 : 1) * (p.season === 'winter' ? 1.6 : 1);
    for (var i = 0; i < items.length; i++) {
      var it = items[i];
      var depth = clamp(1 - (it.y - S.yH) / 0.15, 0, 1) * 0.35;
      var hk = houseInks(S, depth);
      if (it.h) {
        var h = it.h; h.burnt = S.houses.indexOf(h) === fireIdx;
        var lit = [];
        drawHouse(g, S, h, hk, lit);
        if (lit.length && h.d < litP) S.lights.push(lit[0]);
        if (h.burnt) S.fireAt = { x: h.smoke[0], y: h.top, s: h.s, base: h.y };
        else if (h.c < smokeP) S.smokes.push({ x: h.smoke[0], y: h.smoke[1], s: h.s, ph: h.a * 50 });
      } else if (it.tower) {
        var lt = [];
        drawTower(g, S, it.tower, hk, lt);
        if (S.dark) S.lights.push(lt[0]);
      } else {
        var t = it.t, r = t.s * 1.1, dc = ink.atm(mixc(ink.tree, ink.dark, 0.15), depth), lc = ink.atm(ink.tree2, depth);
        var tr = makeRng(S.seed, 'vt' + t.idx);
        if (t.b < 0.4) { // cedar
          g.fillStyle = css(dc); spire(g, t.x, t.y, r * 3.4, r * 1.1, 0);
          if (S.snow > 0.5) { g.fillStyle = css(hk.snow, 0.8); spire(g, t.x, t.y - r * 1.5, r * 1.7, r * 0.6, 0); }
        } else if (S.bare && !(S.snow > 0.5 && t.c < 0.3)) {
          bareTree(g, t.x, t.y, r * 3.2, dc, tr, r * 0.18);
        } else {
          var light = S.maple && t.c < 0.5 ? ink.atm(ink.bloom, depth) : S.blossom && t.c < 0.45 ? ink.atm(ink.bloom, depth) : lc;
          var dark2 = light === lc ? dc : mixc(light, ink.dark, 0.3);
          g.fillStyle = css(dc); g.fillRect(t.x - r * 0.08, t.y - r * 0.8, r * 0.16, r * 0.8);
          crown(g, t.x, t.y - r * 1.2, r * 1.1, dark2, light, tr, S.snow > 0.5 ? hk.snow : null);
          if (p.season === 'autumn' && t.d < 0.35 && !S.bare) { // a persimmon tree with fruit
            g.fillStyle = css(ink.land('#e0752f'));
            for (var f = 0; f < 9; f++) { g.beginPath(); g.arc(t.x + tr.range(-r, r), t.y - r * 1.2 + tr.range(-r * 0.6, r * 0.5), r * 0.09, 0, TAU); g.fill(); }
          }
        }
      }
    }
    if (p.kind === 'town') drawTownWall(g, S, houseInks(S, 0.1));
    if (p.mourning) { // white banners at one house
      var mh = S.houses[Math.floor(makeRng(S.seed, 'mourn')() * Math.min(5, S.houses.length))];
      var bs = mh.s;
      g.strokeStyle = css(ink.dark); g.lineWidth = bs * 0.06;
      for (var b = 0; b < 2; b++) {
        var bx = mh.x + (b ? 1 : -1) * bs * 0.9, by = mh.y;
        g.beginPath(); g.moveTo(bx, by); g.lineTo(bx, by - bs * 1.8); g.stroke();
        g.fillStyle = css(mixc(ink.paper, ink.haze, S.dark ? 0.5 : 0.1)); g.fillRect(bx, by - bs * 1.75, bs * 0.25, bs * 1.1);
      }
    }
  }

  function roadCurve(S) {
    var bx = S.A * 0.5 - S.side * S.A * makeRng(S.seed, 'road').range(-0.02, 0.12);
    if (S.shore) bx = lerp(S.vx, S.shoreX(1), 0.45);
    if (S.river) { var c = S.riverC(1); bx = S.side < 0 ? Math.min(bx, c - S.riverW(1) - 0.12) : Math.max(bx, c + S.riverW(1) + 0.12); }
    var end = [S.vx + S.side * 0.02, S.vy + 0.012];
    S.roadEnd = end;
    return [[bx, 1.03], [bx + S.side * 0.02, 0.85], [S.vx - S.side * 0.2, S.vy + 0.06], end];
  }
  function bez(P, t) {
    var u = 1 - t;
    return [u * u * u * P[0][0] + 3 * u * u * t * P[1][0] + 3 * u * t * t * P[2][0] + t * t * t * P[3][0],
            u * u * u * P[0][1] + 3 * u * u * t * P[1][1] + 3 * u * t * t * P[2][1] + t * t * t * P[3][1]];
  }
  function drawRoad(g, S) {
    var ink = S.ink, P = S.roadP, L = [], Rr = [];
    for (var i = 0; i <= 40; i++) {
      var t = i / 40, a = bez(P, t), b = bez(P, Math.min(1, t + 0.01)), dx = b[0] - a[0], dy = b[1] - a[1], n = Math.hypot(dx, dy) || 1;
      var w = lerp(0.055, 0.004, Math.pow(t, 0.6));
      L.push(a[0] - dy / n * w, a[1] + dx / n * w * 0.3); Rr.push(a[0] + dy / n * w, a[1] - dx / n * w * 0.3);
    }
    var pts = L.slice();
    for (var j = Rr.length - 2; j >= 0; j -= 2) pts.push(Rr[j], Rr[j + 1]);
    g.fillStyle = css(S.dark ? mixc(ink.road, ink.near, 0.35) : ink.road); poly(g, pts); g.fill();
    if (S.snow > 0.5) { // wheel ruts in the snow
      g.strokeStyle = css(ink.snowShade); g.lineWidth = 0.0015;
      for (var k = -1; k <= 1; k += 2) {
        g.beginPath();
        for (var q = 0; q <= 30; q++) { var tt = q / 30 * 0.97, aa = bez(P, tt), ww = lerp(0.03, 0.002, Math.pow(tt, 0.6)); g.lineTo(aa[0] + k * ww, aa[1]); }
        g.stroke();
      }
    }
  }

  function drawBank(g, S) {
    var ink = S.ink, A = S.A, p = S.p, rr = makeRng(S.seed, 'bank');
    var col = S.snow > 0.5 ? mixc(ink.snow, ink.snowShade, S.dark ? 0.5 : 0.25) : mixc(ink.near, ink.dark, S.dark ? 0.62 : 0.32);
    g.fillStyle = css(col);
    g.beginPath(); g.moveTo(-0.01, 1.01);
    for (var x = -0.01; x <= A + 0.01; x += 0.004) g.lineTo(x, S.bank(x));
    g.lineTo(A + 0.01, 1.01); g.closePath(); g.fill();
    // a lighter stroke along the crest: the second block
    if (S.snow <= 0.5) {
      g.strokeStyle = css(mixc(col, ink.near, 0.45)); g.lineWidth = 0.004;
      g.beginPath(); for (var x2 = 0; x2 <= A; x2 += 0.004) g.lineTo(x2, S.bank(x2) + 0.004); g.stroke();
    }
    S.bankCol = col;
  }

  function drawBack(g, S) {
    drawSky(g, S);
    drawRanges(g, S);
    drawGround(g, S);
    drawFields(g, S);
    drawWater(g, S);
    // ground bokashi: the near ground deepens toward the bottom edge of the block
    var ga = { dawn: 0.28, day: 0.18, dusk: 0.5, night: 0.45 }[S.p.time] * (S.snow > 0.5 ? 0.6 : 1);
    var gg = g.createLinearGradient(0, S.vy + 0.08, 0, 1);
    gg.addColorStop(0, css(S.ink.dark, 0)); gg.addColorStop(1, css(S.ink.dark, ga));
    g.fillStyle = gg; g.fillRect(0, S.vy + 0.08, S.A, 1);
    if (S.p.weather === 'mist') mistBand(g, S, S.vy - 0.02, 0.05, 0.55);
    S.roadP = roadCurve(S);
    drawVillage(g, S);
    drawRoad(g, S);
    if (S.p.weather === 'mist') mistBand(g, S, S.vy + 0.05, 0.06, 0.5);
    drawBank(g, S);
  }

  // ------------------------------------------------------------------ the front layer
  function drawFramingTree(g, S) {
    var ink = S.ink, p = S.p, rr = makeRng(S.seed, 'frame'), sp = S.species;
    var inward = S.side;                       // the tree leans toward the village side? no: toward the centre
    inward = S.fx < S.A / 2 ? 1 : -1;
    var baseX = S.fx, baseY = S.bank(S.fx) + 0.02;
    var trunk = mixc(ink.dark, ink.wood, S.dark ? 0.15 : 0.35);
    var foliage = mixc(ink.tree, ink.dark, S.dark ? 0.35 : 0.2), foliage2 = mixc(ink.tree, ink.tree2, 0.5);
    var snowy = S.snow > 0.5;
    if (sp === 'cedar') {
      for (var i = 2; i >= 0; i--) {
        var x = baseX + inward * (i * rr.range(0.05, 0.08) - 0.03), w = rr.range(0.012, 0.018) * (1 - i * 0.2);
        var fc = mixc(foliage, ink.haze, i * 0.15), tc = mixc(trunk, ink.haze, i * 0.15);
        g.fillStyle = css(tc); g.fillRect(x - w / 2, -0.05, w, 1.1);
        g.fillStyle = css(fc);
        var fb = rr.range(0.5, 0.68) - i * 0.04, fw = rr.range(0.11, 0.15) * (1 - i * 0.15);
        spire(g, x, fb, fb + 0.35, fw, 0);
        if (snowy) { g.fillStyle = css(ink.snow, 0.92); for (var k = 0; k < 9; k++) { var yy = rr.range(0.0, fb - 0.05), ww = fw * 0.75 * (yy + 0.35) / (fb + 0.35); g.beginPath(); g.ellipse(x + rr.range(-0.2, 0.2) * ww, yy, ww * 0.35, 0.005, 0, Math.PI, TAU); g.fill(); } }
      }
      return;
    }
    // trunk as a tapering curved band
    var topX = baseX + inward * rr.range(0.08, 0.16) + S.lean * S.wind * 0.04, topY = rr.range(0.12, 0.22);
    var c1 = [baseX - inward * 0.04, lerp(baseY, topY, 0.4)], c2 = [topX - inward * 0.06, lerp(baseY, topY, 0.75)];
    var P = [[baseX, baseY], c1, c2, [topX, topY]];
    var W0 = sp === 'willow' ? 0.022 : 0.028;
    var left = [], right = [];
    for (var t = 0; t <= 1.0001; t += 0.05) {
      var a = bez(P, t), b = bez(P, Math.min(1, t + 0.01)), dx = b[0] - a[0], dy = b[1] - a[1], n = Math.hypot(dx, dy) || 1, w = W0 * (1 - 0.7 * t);
      left.push(a[0] - dy / n * w, a[1] + dx / n * w); right.push(a[0] + dy / n * w, a[1] - dx / n * w);
    }
    var pts = left.slice(); for (var j = right.length - 2; j >= 0; j -= 2) pts.push(right[j], right[j + 1]);
    g.fillStyle = css(trunk); poly(g, pts); g.fill();
    if (!S.dark) { // lit edge of the trunk
      g.fillStyle = css(mixc(trunk, ink.haze, 0.25));
      var lp = []; for (var q = 0; q < left.length; q += 2) lp.push(left[q] * 0.7 + right[q] * 0.3, left[q + 1] * 0.7 + right[q + 1] * 0.3);
      var pts2 = left.slice(); for (var j2 = lp.length - 2; j2 >= 0; j2 -= 2) pts2.push(lp[j2], lp[j2 + 1]);
      poly(g, pts2); g.fill();
    }
    // branches: from points along the trunk, reaching inward and up, ending in pads
    var pads = [];
    var nb = sp === 'pine' ? 6 : 7;
    g.strokeStyle = css(trunk); g.lineCap = 'round';
    for (var bI = 0; bI < (sp === 'willow' ? 0 : nb); bI++) {
      var tt = 0.35 + 0.65 * bI / (nb - 1), a0 = bez(P, tt);
      var dir = (bI % 3 === 2) ? -inward : inward;
      var len = rr.range(0.08, 0.2) * (1.1 - tt * 0.4) * (dir === inward ? 1.2 : 0.55);
      var ex = a0[0] + dir * len, ey = a0[1] - rr.range(-0.01, 0.06) + (sp === 'willow' ? -0.03 : 0);
      g.fillStyle = css(trunk);
      taper(g, a0[0], a0[1], lerp(a0[0], ex, 0.5), a0[1] - rr.range(0.01, 0.05), ex, ey, W0 * (1 - 0.7 * tt) * 1.1, W0 * 0.12);
      pads.push([ex, ey, rr.range(0.05, 0.09) * (sp === 'pine' ? 1 : 1.25)]);
      if (rr() < 0.6) pads.push([lerp(a0[0], ex, 0.55), lerp(a0[1], ey, 0.5) - 0.012, rr.range(0.035, 0.06)]);
    }
    pads.push([topX, topY - 0.01, 0.08]);
    if (sp === 'pine') {
      pads.sort(function (a, b) { return a[1] - b[1]; });
      pads.forEach(function (pd) { pinePad(g, pd[0], pd[1], pd[2] * 1.1, foliage, foliage2, snowy ? ink.snow : null, rr); });
    } else if (sp === 'willow') {
      var wc = S.bare ? mixc(ink.thatch, ink.field, 0.5) : p.season === 'spring' ? mixc(ink.tree2, ink.field, 0.45) : p.season === 'autumn' ? mixc(ink.field, ink.tree2, 0.45) : ink.tree2;
      var wd = mixc(wc, ink.dark, S.dark ? 0.6 : 0.35);
      if (S.dark) wc = mixc(wc, wd, 0.55);
      var arcs = [];
      for (var bI2 = 0; bI2 < 12; bI2++) {
        var tt2 = 0.5 + 0.5 * rr(), a1 = bez(P, tt2);
        var dir2 = rr() < 0.7 ? inward : -inward, reach = rr.range(0.06, 0.2) * (dir2 === inward ? 1.3 : 0.7), rise = rr.range(0.03, 0.1);
        arcs.push([a1[0], a1[1], a1[0] + dir2 * reach * 0.5, a1[1] - rise * 1.6, a1[0] + dir2 * reach, a1[1] - rise * 0.3]);
      }
      g.fillStyle = css(trunk);
      arcs.forEach(function (a) { taper(g, a[0], a[1], a[2], a[3], a[4], a[5], 0.007, 0.0015); });
      var sway = S.wind * (0.012 + S.lean * 0.08);
      [wd, wc].forEach(function (colr, li) {
        g.strokeStyle = css(colr); g.lineCap = 'round';
        arcs.forEach(function (a) {
          var n = S.bare ? 7 : 16;
          for (var k = 0; k < n; k++) {
            var t = 0.25 + 0.75 * rr(), u = 1 - t;
            var px = u * u * a[0] + 2 * u * t * a[2] + t * t * a[4], py = u * u * a[1] + 2 * u * t * a[3] + t * t * a[5];
            var L = rr.range(0.1, 0.38) * (S.bare ? 0.55 : 1) * (li ? 0.8 : 1);
            g.lineWidth = (S.bare ? 0.0012 : li ? 0.0016 : 0.0024);
            g.beginPath(); g.moveTo(px, py); g.quadraticCurveTo(px + sway * 0.2, py + L * 0.6, px + sway, py + L); g.stroke();
          }
        });
      });
    } else { // cherry / maple: a broad crown, or bare branches in the cold months
      if (S.bare) {
        pads.forEach(function (pd) { bareTree(g, pd[0], pd[1] + pd[2] * 0.6, pd[2] * 2.2, trunk, rr, 0.003); });
      } else {
        var cl, cd;
        if (sp === 'cherry') { cl = S.blossom ? mixc(ink.bloom, ink.paper, 0.2) : p.season === 'autumn' ? mixc(ink.bloom, ink.field, 0.5) : ink.tree2; }
        else { cl = (p.season === 'autumn') ? ink.bloom : p.season === 'spring' ? mixc(ink.tree2, ink.field, 0.4) : ink.tree2; }
        cd = mixc(cl, ink.dark, S.dark ? 0.5 : 0.28);
        pads.forEach(function (pd) { lacyCrown(g, pd[0], pd[1], pd[2] * 0.95, cd, cl, trunk, rr); });
        if (S.blossom && sp === 'cherry') { // fallen petals
          g.fillStyle = css(mixc(ink.bloom, ink.paper, 0.3));
          for (var f = 0; f < 60; f++) { var fx = baseX + rr.range(-0.3, 0.3), fy = S.bank(fx) + rr.range(0.0, 0.06); g.fillRect(fx, fy, 0.003, 0.0015); }
        }
      }
    }
  }

  function taper(g, x0, y0, cx, cy, x1, y1, w0, w1) {
    var L = [], R = [];
    for (var i = 0; i <= 12; i++) {
      var t = i / 12, u = 1 - t;
      var x = u * u * x0 + 2 * u * t * cx + t * t * x1, y = u * u * y0 + 2 * u * t * cy + t * t * y1;
      var dx = 2 * u * (cx - x0) + 2 * t * (x1 - cx), dy = 2 * u * (cy - y0) + 2 * t * (y1 - cy), n = Math.hypot(dx, dy) || 1, w = lerp(w0, w1, t) / 2;
      L.push(x - dy / n * w, y + dx / n * w); R.push(x + dy / n * w, y - dx / n * w);
    }
    var pts = L.slice(); for (var j = R.length - 2; j >= 0; j -= 2) pts.push(R[j], R[j + 1]);
    poly(g, pts); g.fill();
  }
  // one shelf of pine needles: a flat underside and a scalloped top
  function padPath(g, x, y, rx, ry, rr) {
    var n = 4 + (rr() * 3 | 0);
    g.beginPath(); g.moveTo(x - rx, y);
    g.quadraticCurveTo(x, y + ry * 0.35, x + rx, y);
    for (var k = n; k > 0; k--) {
      var xa = x - rx + 2 * rx * k / n, xb = x - rx + 2 * rx * (k - 1) / n, mid = (xa + xb) / 2;
      var env = Math.sin(Math.PI * (mid - x + rx) / (2 * rx));
      g.quadraticCurveTo(mid, y - ry * (0.4 + 1.1 * env) * rr.range(0.8, 1.15), xb, y - ry * 0.25 * env);
    }
    g.closePath();
  }
  function pinePad(g, x, y, r, dark, light, snow, rr) {
    var seedv = rr() * 1e9 | 0;
    g.fillStyle = css(dark); padPath(g, x, y, r, r * 0.42, makeRng(seedv, 'a')); g.fill();
    g.fillStyle = css(snow || light); padPath(g, x - r * 0.05, y - r * 0.2, r * 0.8, r * (snow ? 0.3 : 0.24), makeRng(seedv, 'a')); g.fill();
    g.strokeStyle = css(dark); g.lineWidth = r * 0.012;
    g.beginPath();
    for (var k = -12; k <= 12; k++) { var u = k / 12, nx = x + u * r * 0.92, ny = y + r * 0.1 * (1 - u * u); g.moveTo(nx, ny); g.lineTo(nx + r * 0.02, ny + r * 0.09 * (1 - u * u) + r * 0.03); }
    g.stroke();
  }
  // a broadleaf crown seen as many small clusters with the branches showing through
  function lacyCrown(g, x, y, r, dark, light, branch, rr) {
    g.strokeStyle = css(branch); g.lineCap = 'round';
    for (var b = 0; b < 7; b++) {
      var a = Math.PI * (1.1 + 0.8 * b / 6), ex = x + Math.cos(a) * r * 1.1, ey = y + Math.sin(a) * r * 0.6;
      g.lineWidth = r * 0.035; g.beginPath(); g.moveTo(x, y + r * 0.3); g.quadraticCurveTo(lerp(x, ex, 0.5), lerp(y, ey, 0.2), ex, ey); g.stroke();
    }
    var i, px, py, rad, ang, d;
    g.fillStyle = css(dark);
    for (i = 0; i < 34; i++) {
      ang = rr() * TAU; d = Math.sqrt(rr());
      px = x + Math.cos(ang) * d * r * 1.2; py = y + Math.sin(ang) * d * r * 0.62 - r * 0.05;
      rad = r * rr.range(0.11, 0.24);
      g.beginPath(); g.ellipse(px, py, rad * 1.25, rad * 0.8, 0, 0, TAU); g.fill();
    }
    g.fillStyle = css(light);
    for (i = 0; i < 30; i++) {
      ang = Math.PI + rr() * Math.PI; d = Math.sqrt(rr());
      px = x + Math.cos(ang) * d * r * 1.1; py = y + Math.sin(ang) * d * r * 0.62 - r * 0.08;
      rad = r * rr.range(0.08, 0.18);
      g.beginPath(); g.ellipse(px, py, rad * 1.25, rad * 0.75, 0, 0, TAU); g.fill();
    }
  }

  function drawGrasses(g, S) {
    var ink = S.ink, p = S.p, rr = makeRng(S.seed, 'grass'), A = S.A;
    var col = S.snow > 0.5 ? mixc(ink.tree, ink.dark, 0.3) : mixc(S.bankCol, ink.dark, 0.25);
    g.strokeStyle = css(col); g.lineCap = 'round';
    for (var x = 0; x < A; x += rr.range(0.003, 0.01)) {
      if (Math.abs(x - S.roadAtBank) < 0.06) continue;
      var y = S.bank(x) + 0.006, h = rr.range(0.015, 0.045) * (S.snow > 0.5 ? 0.6 : 1), lean = (rr() - 0.5) * 0.02 + S.wind * S.lean * 0.02;
      g.lineWidth = rr.range(0.0008, 0.0018);
      g.beginPath(); g.moveTo(x, y); g.quadraticCurveTo(x + lean * 0.3, y - h * 0.6, x + lean, y - h); g.stroke();
    }
    // autumn: plumes of pampas grass in the foreground
    if (p.season === 'autumn' && !S.bare) {
      var plume = mixc(ink.paper, ink.field, S.dark ? 0.2 : 0.35), pc = S.dark ? mixc(plume, ink.dark, 0.35) : plume;
      for (var i = 0; i < 9; i++) {
        var px = S.fx + (S.fx < A / 2 ? 1 : -1) * rr.range(0.0, 0.35), py = S.bank(px) + 0.004, ph = rr.range(0.1, 0.2), pl = rr.range(-0.04, 0.05) + S.wind * 0.03;
        g.strokeStyle = css(col); g.lineWidth = 0.0014;
        g.beginPath(); g.moveTo(px, py); g.quadraticCurveTo(px + pl * 0.2, py - ph * 0.6, px + pl, py - ph); g.stroke();
        g.strokeStyle = css(pc); g.lineWidth = 0.003;
        for (var k = 0; k < 6; k++) { var u = k / 6, sx = px + pl * (0.85 + u * 0.15), sy = py - ph * (0.82 + u * 0.18); g.beginPath(); g.moveTo(sx, sy); g.lineTo(sx + pl * 0.3 + 0.008 * (k % 2 ? 1 : -1), sy + 0.03); g.stroke(); }
      }
    }
    // spring: small flowers in the bank
    if (p.season === 'spring' && !S.bare) {
      g.fillStyle = css(ink.land('#e8d05a'));
      for (var f = 0; f < 90; f++) { var fx = rr() * A, fy = S.bank(fx) + rr.range(0.005, 0.06); g.beginPath(); g.arc(fx, fy, 0.0018, 0, TAU); g.fill(); }
    }
  }

  function figure(g, x, y, h, col, opts) {
    // tiny standing walker: hat, cloak, legs, staff
    g.fillStyle = css(col);
    var w = h * 0.34;
    poly(g, [x - w * 0.55, y - h * 0.08, x + w * 0.55, y - h * 0.08, x + w * 0.28, y - h * 0.78, x - w * 0.28, y - h * 0.78]); g.fill();
    g.fillRect(x - w * 0.3, y - h * 0.12, w * 0.18, h * 0.12); g.fillRect(x + w * 0.1, y - h * 0.12, w * 0.18, h * 0.12);
    if (opts.hat) { poly(g, [x - w * 0.85, y - h * 0.74, x + w * 0.85, y - h * 0.74, x, y - h * 1.02]); g.fill(); }
    else { g.beginPath(); g.arc(x, y - h * 0.86, h * 0.1, 0, TAU); g.fill(); }
    if (opts.staff) { g.strokeStyle = css(col); g.lineWidth = h * 0.045; g.beginPath(); g.moveTo(x + w * 0.65, y); g.lineTo(x + w * 0.5, y - h * 1.1); g.stroke(); }
    if (opts.pack) { g.fillRect(x - w * 0.55, y - h * 0.7, w * 0.35, h * 0.3); }
  }
  function drawFigures(g, S) {
    var ink = S.ink, p = S.p, P = S.roadP;
    if (p.traveller) {
      var a = bez(P, 0.3), h = 0.075 * (a[1] - S.yH) / 0.35;
      var col = mixc(ink.dark, ink.wood, S.dark ? 0.05 : 0.15);
      figure(g, a[0], a[1], h, col, { hat: true, staff: true, pack: true });
      S.travellerAt = [a[0], a[1], h];
    }
    if (p.mourning) {
      var wc = mixc(ink.paper, ink.haze, S.dark ? 0.45 : 0.08);
      for (var i = 0; i < 6; i++) {
        var b = bez(P, 0.62 + i * 0.035), hh = 0.075 * (b[1] - S.yH) / 0.35;
        figure(g, b[0], b[1], hh, wc, { hat: false });
        if (i === 0 || i === 3) {
          g.strokeStyle = css(ink.dark); g.lineWidth = hh * 0.05;
          g.beginPath(); g.moveTo(b[0] + hh * 0.2, b[1]); g.lineTo(b[0] + hh * 0.2, b[1] - hh * 2.2); g.stroke();
          g.fillStyle = css(wc); g.fillRect(b[0] + hh * 0.2, b[1] - hh * 2.15, hh * 0.35, hh * 1.0);
        }
      }
    }
  }

  function drawFront(g, S) {
    drawFramingTree(g, S);
    drawGrasses(g, S);
    drawFigures(g, S);
  }

  // ------------------------------------------------------------------ live layers (tick)
  function drawLights(g, S, t) {
    var ink = S.ink, p = S.p, glow = TIMES[p.time].glow;
    if (glow <= 0 && !p.fire && !p.festival) return;
    var L = S.lights;
    for (var i = 0; i < L.length; i++) {
      var l = L[i], f = 0.88 + 0.12 * Math.sin(t * 3.1 + l.ph) * Math.sin(t * 1.7 + l.ph * 2);
      var cx = l.x + l.w / 2, cy = l.y + l.h / 2, R = l.s * 1.5;
      var gr = g.createRadialGradient(cx, cy, 0, cx, cy, R);
      gr.addColorStop(0, css(ink.light, 0.28 * glow * f)); gr.addColorStop(1, css(ink.light, 0));
      g.fillStyle = gr; g.beginPath(); g.arc(cx, cy, R, 0, TAU); g.fill();
      g.fillStyle = css(mixc(ink.light, '#fff3d0', 0.3), clamp(glow * 1.2, 0, 1) * f);
      g.fillRect(l.x, l.y, l.w, l.h);
      g.fillStyle = css(ink.dark, 0.5 * glow); g.fillRect(l.x + l.w * 0.48, l.y, l.w * 0.06, l.h); // the lattice
      if (S.river || S.shore) { // reflection, if over water
        var ry = S.vy + (S.vy - l.y) * 0.3 + 0.03;
        if (S.water(cx, ry)) { g.fillStyle = css(ink.light, 0.35 * glow * f); g.fillRect(cx - l.w * 0.3, ry, l.w * 0.6, l.s * 0.6); }
      }
    }
    if (S.travellerAt && p.time === 'night') { // the traveller's lantern
      var T = S.travellerAt, lx = T[0] - T[2] * 0.2, ly = T[1] - T[2] * 0.35;
      var tg = g.createRadialGradient(lx, ly, 0, lx, ly, T[2] * 0.9);
      tg.addColorStop(0, css(ink.light, 0.5)); tg.addColorStop(1, css(ink.light, 0));
      g.fillStyle = tg; g.beginPath(); g.arc(lx, ly, T[2] * 0.9, 0, TAU); g.fill();
    }
  }
  function drawSmoke(g, S, t) {
    var ink = S.ink, p = S.p, col = S.dark ? mixc(ink.haze, ink.skyMid, 0.3) : mixc(ink.haze, ink.paper, 0.5);
    var alpha = (p.shortage ? 0.18 : 0.3) * (p.time === 'night' ? 0.55 : 1) * (p.weather === 'rain' || p.weather === 'storm' ? 0.4 : 1);
    var wind = S.wind * (p.weather === 'storm' ? 3 : 1);
    g.lineCap = 'butt';
    for (var i = 0; i < S.smokes.length; i++) {
      var sm = S.smokes[i], s = sm.s, H = s * (p.shortage ? 1.8 : 3.2);
      var prev = [sm.x, sm.y];
      for (var k = 1; k <= 16; k++) {
        var u = k / 16;
        var nx = sm.x + wind * u * u * H * 1.1 + Math.sin(u * 5 + sm.ph + t * 0.6) * s * 0.15 * u, ny = sm.y - u * H * (1 - 0.35 * u * Math.abs(wind));
        g.strokeStyle = css(col, alpha * (1 - u) * (u < 0.15 ? u / 0.15 : 1));
        g.lineWidth = s * (p.shortage ? 0.08 : 0.12) * (1 + u * 4);
        g.beginPath(); g.moveTo(prev[0], prev[1]); g.lineTo(nx, ny); g.stroke();
        prev = [nx, ny];
      }
    }
  }
  function drawFire(g, S, t) {
    var F = S.fireAt; if (!F) return;
    var ink = S.ink, s = F.s, x = F.x, y = F.y;
    var night = S.dark;
    // the glow
    var R = s * (night ? 9 : 4);
    var gr = g.createRadialGradient(x, y + s, 0, x, y + s, R);
    gr.addColorStop(0, css('#ff8a3a', night ? 0.55 : 0.25)); gr.addColorStop(1, css('#ff6a2a', 0));
    g.fillStyle = gr; g.beginPath(); g.arc(x, y + s, R, 0, TAU); g.fill();
    // a column of smoke, leaning with the wind
    var sc = night ? mixc(ink.skyMid, ink.haze, 0.3) : mixc(ink.dark, ink.haze, 0.5), lit = mixc('#ff8a3a', sc, 0.5);
    for (var k = 15; k >= 0; k--) {
      var u = k / 15, r = s * (0.6 + u * 3.2);
      g.fillStyle = css(mixc(lit, sc, Math.min(1, u * 2.5)), 0.35 * (1 - u * 0.6));
      g.beginPath(); g.ellipse(x + S.wind * u * u * s * 14 + Math.sin(u * 7 + t) * s * 0.5, y - s * 0.3 - u * s * 11, r * 1.3, r, 0, 0, TAU); g.fill();
    }
    // flames
    var fl = ['#ffd27a', '#ff9a3a', '#e8502a'];
    for (var j = 2; j >= 0; j--) {
      g.fillStyle = css(fl[j]);
      for (var q = 0; q < 5; q++) {
        var fx = x + (q - 2) * s * 0.4, fh = s * (2.4 - j * 0.6) * (0.7 + 0.3 * Math.sin(t * 9 + q * 1.7 + j));
        poly(g, [fx - s * 0.3 * (1 - j * 0.2), y + s * 0.35, fx + s * 0.3 * (1 - j * 0.2), y + s * 0.35, fx + S.wind * s * 0.2, y + s * 0.35 - fh * (1 + j * 0.2)]); g.fill();
      }
    }
  }
  function drawFestival(g, S, t) {
    var p = S.p; if (!p.festival) return;
    var ink = S.ink, hs = S.houses.slice(0, Math.min(S.houses.length, 12)).sort(function (a, b) { return a.x - b.x; });
    var lit = S.dark || p.time === 'dawn';
    var red = ink.land('#d4472f'), warm = mixc(ink.light, '#ffe2a0', 0.3);
    for (var i = 0; i < hs.length; i++) {
      var a = hs[i], b = null, bd = 9;
      for (var j0 = 0; j0 < hs.length; j0++) { var c = hs[j0]; if (c.x <= a.x) continue; var dd = (c.x - a.x) + Math.abs(c.y - a.y) * 3; if (dd < bd) { bd = dd; b = c; } }
      if (!b || b.x - a.x > 0.16) continue;
      var ax = a.x, ay = a.y - a.hw * a.s * 1.2, bx = b.x, by = b.y - b.hw * b.s * 1.2, sag = 0.012;
      g.strokeStyle = css(ink.dark, 0.6); g.lineWidth = 0.0007;
      g.beginPath(); g.moveTo(ax, ay); g.quadraticCurveTo((ax + bx) / 2, (ay + by) / 2 + sag * 2, bx, by); g.stroke();
      var n = Math.max(3, Math.round(Math.abs(bx - ax) / 0.008));
      for (var k = 1; k < n; k++) {
        var u = k / n, x = lerp(ax, bx, u), y = lerp(ay, by, u) + 4 * sag * u * (1 - u), r = a.s * 0.2;
        if (lit) {
          var gg = g.createRadialGradient(x, y, 0, x, y, r * 4);
          gg.addColorStop(0, css(warm, 0.35)); gg.addColorStop(1, css(warm, 0));
          g.fillStyle = gg; g.beginPath(); g.arc(x, y, r * 4, 0, TAU); g.fill();
          g.fillStyle = css(k % 3 ? warm : mixc(red, warm, 0.4), 0.95);
        } else g.fillStyle = css(red);
        g.beginPath(); g.ellipse(x, y + r, r * 0.8, r, 0, 0, TAU); g.fill();
      }
    }
    // the bonfire before the village
    var bx2 = S.roadEnd[0] - S.side * 0.03, by2 = S.roadEnd[1] + 0.012, s = S.houseScale(by2);
    if (lit) {
      var R = s * 6, bg = g.createRadialGradient(bx2, by2, 0, bx2, by2, R);
      bg.addColorStop(0, css('#ffb050', 0.55)); bg.addColorStop(1, css('#ff9040', 0));
      g.fillStyle = bg; g.beginPath(); g.arc(bx2, by2, R, 0, TAU); g.fill();
    }
    var fcols = ['#ffe09a', '#ffa040', '#e25a2a'];
    for (var j = 2; j >= 0; j--) {
      g.fillStyle = css(fcols[j]);
      var fh = s * (1.4 - j * 0.35) * (0.8 + 0.2 * Math.sin(t * 8 + j));
      poly(g, [bx2 - s * 0.45 * (1 - j * 0.25), by2, bx2 + s * 0.45 * (1 - j * 0.25), by2, bx2, by2 - fh]); g.fill();
    }
  }
  function drawRainSnow(g, S, t) {
    var p = S.p, ink = S.ink, A = S.A;
    if (p.weather === 'rain' || p.weather === 'storm') {
      var rr = makeRng(S.seed, 'rain'), storm = p.weather === 'storm';
      var n = Math.round((storm ? 900 : 520) * A), ang = (storm ? 0.42 : 0.16) * (S.wind > 0 ? 1 : -1);
      var col = S.dark ? mixc(ink.haze, '#ffffff', 0.2) : mixc(ink.dark, ink.haze, 0.45);
      g.strokeStyle = css(col, S.dark ? 0.35 : 0.42); g.lineWidth = 0.0009; g.lineCap = 'butt';
      g.beginPath();
      for (var i = 0; i < n; i++) {
        var L = rr.range(0.05, 0.13), sp = rr.range(1.6, 2.4);
        var y = ((rr() + t * sp) % 1.2) - 0.1, x = ((rr() * (A + 0.4) + Math.sin(ang) * (t * sp)) % (A + 0.4)) - 0.2;
        g.moveTo(x, y); g.lineTo(x + Math.sin(ang) * L, y + Math.cos(ang) * L);
      }
      g.stroke();
    } else if (p.weather === 'snow') {
      var sr = makeRng(S.seed, 'snow'), n2 = Math.round(380 * A);
      g.fillStyle = css(p.time === 'night' ? '#dde4f2' : '#fbf8f2', 0.9);
      for (var j = 0; j < n2; j++) {
        var r = Math.pow(sr(), 2.2) * 0.006 + 0.0012, fs = 0.05 + r * 12;
        var yy = ((sr() + t * fs) % 1.05) - 0.02, xx = ((sr() * A + Math.sin(t * 0.7 + j) * 0.01 + S.wind * t * 0.02) % A + A) % A;
        g.beginPath(); g.arc(xx, yy, r, 0, TAU); g.fill();
      }
    }
  }
  function drawFireflies(g, S, t) {
    var p = S.p; if (!p.fireflies || !(p.time === 'night' || p.time === 'dusk')) return;
    var rr = makeRng(S.seed, 'ff'), n = 70;
    for (var i = 0; i < n; i++) {
      var bx = rr() * S.A, by = lerp(S.vy + 0.03, 1.0, Math.pow(rr(), 0.7)), ph = rr() * 10;
      var x = bx + Math.sin(t * 0.5 + ph) * 0.01, y = by + Math.sin(t * 0.37 + ph * 1.3) * 0.006;
      var on = 0.55 + 0.45 * Math.sin(t * 2.2 + ph * 3);
      var r = 0.0016 + 0.0028 * (y - S.yH) / 0.4;
      var gr = g.createRadialGradient(x, y, 0, x, y, r * 5);
      gr.addColorStop(0, css('#e9f78f', 0.45 * on)); gr.addColorStop(1, css('#e9f78f', 0));
      g.fillStyle = gr; g.beginPath(); g.arc(x, y, r * 5, 0, TAU); g.fill();
      g.fillStyle = css('#f6ffc4', on); g.beginPath(); g.arc(x, y, r, 0, TAU); g.fill();
    }
  }

  // ------------------------------------------------------------------ paper
  var grainCache = {};
  function grainLayer(W, H, yHpx) {
    var key = W + 'x' + H + ':' + yHpx;
    if (grainCache[key]) return grainCache[key];
    var cv = document.createElement('canvas'); cv.width = W; cv.height = H;
    var g = cv.getContext('2d'), img = g.createImageData(W, H), d = img.data;
    for (var y = 0; y < H; y++) {
      var ny = y / H;
      var skyW = clamp((yHpx / H - ny) * 6, 0, 1);
      for (var x = 0; x < W; x++) {
        var nx = x / H;
        var mott = (vnoise2(nx * 9, ny * 9, 11) - 0.5) * 0.9 + (vnoise2(nx * 36, ny * 36, 12) - 0.5) * 0.5;
        var fibre = vnoise2(nx * 25, ny * 700, 13) - 0.5;
        var speck = h2(x, y, 14) - 0.5;
        var wood = 0;
        if (skyW > 0) { // wood grain of the sky block
          var wv = Math.sin((ny * 70 + vnoise2(nx * 1.2, ny * 4, 15) * 7) * Math.PI);
          wood = (wv > 0.9 ? (wv - 0.9) * 10 : 0) * skyW * vnoise2(nx * 3, ny * 3, 16);
        }
        var v = mott * 0.07 + fibre * 0.07 + speck * 0.05 - wood * 0.05;
        var i = (y * W + x) * 4;
        if (v > 0) { d[i] = 250; d[i + 1] = 243; d[i + 2] = 226; d[i + 3] = v * 255; }
        else { d[i] = 45; d[i + 1] = 35; d[i + 2] = 30; d[i + 3] = -v * 255; }
      }
    }
    g.putImageData(img, 0, 0);
    grainCache = {}; grainCache[key] = cv;
    return cv;
  }

  // ------------------------------------------------------------------ API
  function layer(W, H) { var c = document.createElement('canvas'); c.width = W; c.height = H; return c; }

  function paint(canvas, params) {
    var t0 = (typeof performance !== 'undefined' ? performance.now() : Date.now());
    var p = normalise(params);
    var W = canvas.width, H = canvas.height, A = W / H;
    var S = compose(p, A);
    S.ink = buildInks(p);
    makeSites(S);
    dress(S);
    var back = layer(W, H), front = layer(W, H);
    var gb = back.getContext('2d'); gb.setTransform(H, 0, 0, H, 0, 0); drawBack(gb, S);
    S.roadAtBank = bez(S.roadP, 0.1)[0];
    var gf = front.getContext('2d'); gf.setTransform(H, 0, 0, H, 0, 0); drawFront(gf, S);
    var grain = grainLayer(W, H, Math.round(S.yH * H));
    var ctx = canvas.getContext('2d');
    var view = {
      scene: S, params: p,
      animated: !!(S.lights.length || S.smokes.length || S.fireAt || p.festival || p.fireflies || p.weather === 'rain' || p.weather === 'storm' || p.weather === 'snow'),
      tick: function (t) {
        t = t || 0;
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.clearRect(0, 0, W, H);
        ctx.drawImage(back, 0, 0);
        ctx.setTransform(H, 0, 0, H, 0, 0);
        drawSmoke(ctx, S, t); drawFire(ctx, S, t); drawLights(ctx, S, t); drawFestival(ctx, S, t);
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.drawImage(front, 0, 0);
        ctx.setTransform(H, 0, 0, H, 0, 0);
        drawRainSnow(ctx, S, t); drawFireflies(ctx, S, t);
        ctx.setTransform(1, 0, 0, 1, 0, 0);
        ctx.drawImage(grain, 0, 0);
      }
    };
    view.tick(0);
    view.ms = (typeof performance !== 'undefined' ? performance.now() : Date.now()) - t0;
    return view;
  }

  root.UtakataPaint = { paint: paint, normalise: normalise, version: 1 };
})(typeof window !== 'undefined' ? window : this);
