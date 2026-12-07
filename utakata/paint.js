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
    var dv = ((p.seed >>> 0) + p.day * 7 + p.month * 3) % 3;     // three kinds of evening
    if (p.time === 'dusk' && dv === 1) { ink.skyLow = hex('#e48d7c'); ink.skyMid = hex('#56466f'); }
    if (p.time === 'dusk' && dv === 2) { ink.skyLow = hex('#f0bd66'); ink.skyMid = hex('#6f5a74'); }
    ink.duskKind = dv;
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
    if (p.time === 'night') ink.plaster = mixc(ink.plaster, '#5d6a92', 0.35);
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
    p.shot = ['approach', 'street', 'threshold'].indexOf(q.shot) >= 0 ? q.shot : 'approach';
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
    S.shot = p.shot;
    var hv = makeRng(seed, 'horizon');
    S.yH += hv.range(-0.075, 0.05);                                   // a high or a low horizon, fixed for the place
    S.vy = S.yH + (S.vy - S.yH) * hv.range(0.85, 1.25);
    if (hv() < 0.25) S.vx = A * hv.range(0.44, 0.56);                 // sometimes the village sits in the middle
    S.accent = ['none', 'cedars', 'watch', 'none', 'pine'][hv() * 5 | 0];
    if (p.shot !== 'approach') { var er = makeRng(seed, 'eye-' + p.shot); S.yH = p.shot === 'street' ? er.range(0.42, 0.48) : er.range(0.56, 0.62); }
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
      if (S.river && Math.abs(x - S.riverC(0.97)) < S.riverW(0.97) * 0.95) return 1.04;
      if (S.shore && S.water(x, 0.97)) return 1.04;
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
    if (p.time === 'dusk' && (p.weather === 'clear' || p.weather === 'cloud' || p.weather === 'drought') && S.shot === 'approach') {
      // three kinds of sunset: a low disc, a disc cut by a cloud bar, or only the afterglow
      var sm = (S.seed + p.day + p.month) % 3, sr = makeRng(S.seed, 'sunset' + p.day);
      var sy = yH - sr.range(0.02, 0.1), rad = sr.range(0.03, 0.05), sc = ink.duskKind === 2 ? mixc(ink.sun, '#f2a33a', 0.5) : ink.sun;
      if (sm === 0) { g.fillStyle = css(sc); g.beginPath(); g.arc(S.sunX, sy, rad, 0, TAU); g.fill(); }
      else if (sm === 1) {
        g.fillStyle = css(sc); g.beginPath(); g.arc(S.sunX, sy - 0.03, rad, 0, TAU); g.fill();
        var cb = mixc(ink.skyMid, ink.skyTop, 0.35);
        for (var k = 0; k < 3; k++) { var by = sy - 0.03 - rad * 0.6 + k * rad * 0.55, bw = sr.range(0.25, 0.5); g.fillStyle = css(cb); g.fillRect(S.sunX - bw * sr.range(0.3, 0.7), by, bw, rad * 0.28); g.fillStyle = css(mixc(sc, ink.skyLow, 0.4)); g.fillRect(S.sunX - bw * 0.3, by + rad * 0.24, bw * 0.6, Math.max(rad * 0.05, 1 * (S.px || 0.001))); }
      }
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
      g.strokeStyle = css(mixc(col, ink.dark, 0.35 - d * 0.2), 0.8); g.lineWidth = S.kw * (1.2 - d * 0.5); g.beginPath(); for (var ri = 0; ri < R.N; ri++) g.lineTo(ri * R.step, R.ys[ri]); g.stroke();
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
    var terr = S.terrain === 'hill' || S.terrain === 'mountain';
    var y0 = S.vy + 0.03, y1 = 1.04, nr = terr ? 9 : 7;
    var tones = fieldTones(S);
    var rows = [];
    for (var k = 0; k <= nr; k++) rows.push(y0 + (y1 - y0) * Math.pow(k / nr, 1.5) + (k > 0 && k < nr ? rr.range(-0.003, 0.003) : 0));
    // every field edge follows the same gentle contour of the land, deepening toward us: curves, not boards
    var ph = rr() * 9, ph2 = rr() * 9, fq = rr.range(1.1, 1.9), curv = terr ? 0.42 : 0.16;
    var wave = function (x) { return Math.sin(x * fq + ph) * 0.7 + Math.sin(x * fq * 2.3 + ph2) * 0.3; };
    var rowAt = function (k, x) { var kk = clamp(k, 0, nr); var base = rows[Math.floor(kk)] + (rows[Math.ceil(kk)] - rows[Math.floor(kk)]) * (kk - Math.floor(kk)); return base + (base - S.yH) * curv * 0.5 * wave(x) * Math.min(1, kk / 2); };
    S.rowAt = rowAt;
    var step = 0.01;
    var curve = function (k, xa, xb) { var out = []; for (var x = xa; x <= xb + 1e-6; x += step) out.push(x, rowAt(k, x)); return out; };
    var bund = tones ? mixc(tones[1], ink.dark, S.snow > 0.8 ? 0.25 : 0.25) : mixc(ink.near, ink.dark, 0.3);
    var vpx = S.vx + S.side * 0.15, vpy = S.yH - 0.3;
    var xAt = function (b, y) { return vpx + (b - vpx) * (y - vpy) / (1 - vpy); };
    var cutsAll = [];
    for (var r = 0; r < nr; r++) {
      var nearness = (r + 0.5) / nr;
      var cuts = [-0.3], n = rr() * (terr ? 2 : 3) | 0, last = -1;
      for (var c = 0; c < n; c++) cuts.push(rr.range(0.1, A - 0.1));
      cuts.push(A + 0.3); cuts.sort(function (a, b) { return a - b; });
      for (var i = 0; i < cuts.length - 1; i++) {
        var col, ti;
        if (!tones) {
          col = mixc(mixc(ink.skyLow, ink.skyMid, rr.range(0.0, 0.35)), ink.skyTop, 0.05 + 0.4 * nearness);
          if (rr() < 0.15) col = mixc(ink.near, ink.tree2, 0.3);
        } else { do { ti = rr() * tones.length | 0; } while (ti === last && tones.length > 1); last = ti; col = tones[ti]; }
        var top = curve(r, cuts[i], cuts[i + 1]), bot = curve(r + 1, cuts[i], cuts[i + 1]);
        var pts = top.slice(); for (var j = bot.length - 2; j >= 0; j -= 2) pts.push(bot[j], bot[j + 1]);
        g.fillStyle = css(col); poly(g, pts); g.fill();
        if (S.snow > 0.3 && S.snow <= 0.8) {
          g.fillStyle = css(ink.snow, 0.95);
          for (var q = 0; q < 2; q++) { var cx = rr.range(cuts[i], cuts[i + 1]), cy = lerp(rowAt(r, cx), rowAt(r + 1, cx), rr.range(0.3, 0.7)), hh = rowAt(r + 1, cx) - rowAt(r, cx); g.beginPath(); g.ellipse(cx, cy, hh * rr.range(1.5, 5), hh * 0.3, 0, 0, TAU); g.fill(); }
        }
        if (i > 0) cutsAll.push([r, cuts[i]]);
      }
      // rows of young plants / stubble following the contour, on the near strips by day
      if (r >= 2 && !S.flooded && S.snow <= 0.8 && !S.dark) {
        g.strokeStyle = css(mixc(tones ? tones[0] : ink.near, ink.dark, 0.14), 0.4); g.lineWidth = 0.0007 + 0.0009 * nearness;
        g.beginPath();
        for (var fI = 1; fI < 2 + r; fI++) { var kk = r + fI / (2 + r); for (var x = -0.05; x <= A + 0.05; x += 0.02) { var yy = rowAt(kk, x); if (x < -0.04) g.moveTo(x, yy); else g.lineTo(x, yy); } }
        g.stroke();
      }
    }
    // terrace risers and bunds: the carved lines of the land
    g.lineCap = 'round'; g.lineJoin = 'round';
    for (var r2 = 1; r2 < nr; r2++) {
      var nearK = r2 / nr, pts2 = curve(r2, -0.05, A + 0.05);
      if (terr) { // the riser: a dark earth band under each terrace edge
        g.strokeStyle = css(mixc(S.snow > 0.8 ? ink.snowShade : ink.near, ink.dark, 0.35)); g.lineWidth = (rows[r2 + 1] - rows[r2]) * 0.22;
        g.beginPath(); for (var t = 0; t < pts2.length; t += 2) g.lineTo(pts2[t], pts2[t + 1] + (rows[r2 + 1] - rows[r2]) * 0.1); g.stroke();
      }
      g.strokeStyle = css(bund, 0.85); g.lineWidth = Math.max(S.kw * 0.8, 0.0007 + 0.0022 * nearK);
      g.beginPath(); for (var t2 = 0; t2 < pts2.length; t2 += 2) g.lineTo(pts2[t2], pts2[t2 + 1]); g.stroke();
      if (S.dark && S.p.time === 'night') { g.strokeStyle = css(mixc(ink.skyMid, '#c9d4ec', 0.4), 0.35); g.lineWidth = S.kw * 0.7; g.beginPath(); for (var t3 = 0; t3 < pts2.length; t3 += 2) g.lineTo(pts2[t3], pts2[t3 + 1] - S.kw); g.stroke(); }
    }
    g.strokeStyle = css(bund, 0.8);
    cutsAll.forEach(function (cI) { var r3 = cI[0], x = cI[1], ya = rowAt(r3, x), x2 = xAt(x, rowAt(r3 + 1, x)) - xAt(x, ya) + x, yb = rowAt(r3 + 1, x2); g.lineWidth = Math.max(S.kw * 0.8, 0.0007 + 0.0022 * r3 / nr); g.beginPath(); g.moveTo(x, ya); g.lineTo(x2, yb); g.stroke(); });
    S.fieldRows = rows; S.fieldX = xAt;
    if (p.weather === 'drought') {
      g.strokeStyle = css(mixc(tones[1], ink.dark, 0.35), 0.6); g.lineWidth = 0.0009;
      for (var cI2 = 0; cI2 < 70; cI2++) {
        var cx2 = rr() * A, cy2 = lerp(y0, y1, Math.pow(rr(), 0.6)), sc = 0.012 * (cy2 - S.yH) / 0.3;
        g.beginPath(); g.moveTo(cx2, cy2);
        for (var q2 = 0; q2 < 4; q2++) { cx2 += rr.range(-sc, sc); cy2 += rr.range(-sc, sc) * 0.3; g.lineTo(cx2, cy2); }
        g.stroke();
      }
    }
    if (!S.flooded && !terr) drawMirrors(g, S, rows);
    if (p.harvest) drawHarvest(g, S, rows, xAt, null, rr);
    drawHedgerows(g, S, rows);
  }
  // belts of planting along field edges, each with a species fixed for the place:
  // clipped tea hedges, a bamboo clump, a cedar row, pollarded mulberries
  function drawHedgerows(g, S, rows) {
    var ink = S.ink, rr = makeRng(S.seed, 'hedge'), A = S.A, terr = S.terrain === 'hill' || S.terrain === 'mountain';
    var at = S.rowAt || function (k) { return rows[k]; };
    var kinds = ['tea', 'bamboo', 'cedar', 'mulberry'];
    var lines = [{ r: 1 + (rr() * 2 | 0), from: rr.range(-0.05, 0.2), len: rr.range(0.3, 0.5), kind: kinds[rr() * 4 | 0] },
                 { r: 3 + (rr() * 2 | 0), from: rr.range(0.5, 0.75), len: rr.range(0.15, 0.3), kind: kinds[rr() * 4 | 0] }];
    if (S.terrain === 'forest' || S.terrain === 'mountain') lines[0].kind = 'cedar';
    for (var i = 0; i < lines.length; i++) {
      var L = lines[i], depth = clamp(1 - (rows[L.r] - S.yH) / 0.3, 0, 1) * 0.4;
      var dc = ink.atm(mixc(ink.tree, ink.dark, S.dark ? 0.4 : 0.25), depth);
      var lc = ink.atm(mixc(ink.tree2, ink.tree, 0.3), depth), key = ink.atm(ink.dark, depth);
      if (S.dark) lc = mixc(lc, dc, 0.5);
      if (S.snow > 0.5) lc = ink.atm(ink.snow, depth);
      var x0 = (S.side < 0 ? A * (1 - L.from - L.len) : A * L.from), x1 = x0 + A * L.len, hr = makeRng(S.seed, 'hb' + i);
      var ok = function (x) { var y = at(L.r, x); return !S.water(x, y) && !(Math.abs(x - S.vx) < 0.1 && i === 0); };
      if (L.kind === 'tea') { // two or three clipped rows, rounded tops, following the contour
        for (var tr = 0; tr < 3; tr++) {
          var kk = L.r + tr * 0.33, top = [], bot = [];
          for (var x = x0; x <= x1; x += 0.006) { if (!ok(x)) { if (top.length) break; continue; } var y = at(kk, x), sh = S.houseScale(y) * 0.32; top.push(x, y - sh); bot.push(x, y + sh * 0.12); }
          if (top.length < 6) continue;
          var pts = top.slice(); for (var j = bot.length - 2; j >= 0; j -= 2) pts.push(bot[j], bot[j + 1]);
          // round the ends
          block(g, S, pts, dc, key, S.kw * 0.8);
          var cap = top.slice(); for (var j2 = top.length - 2; j2 >= 0; j2 -= 2) cap.push(top[j2], top[j2 + 1] + S.houseScale(top[j2 + 1]) * (S.snow > 0.5 ? 0.14 : 0.1));
          g.fillStyle = css(lc); poly(g, cap); g.fill();
        }
      } else if (L.kind === 'bamboo') {
        var bc = ink.atm(mixc(ink.tree2, ink.field, 0.3), depth), bd = mixc(bc, ink.dark, S.dark ? 0.6 : 0.35);
        if (S.snow > 0.5) bc = mixc(bc, ink.snow, 0.3);
        for (var cx = x0; cx < x1; cx += hr.range(0.04, 0.09)) {
          if (!ok(cx)) continue;
          var yb = at(L.r, cx), s = S.houseScale(yb), hgt = s * hr.range(2.4, 3.6), lean = hr.range(-0.25, 0.25) + S.wind * 0.1;
          // the leafy crown: feathered tufts drooping from the tops
          g.fillStyle = css(bd);
          for (var q = 0; q < 26; q++) { var u = hr(), lx = cx + lean * hgt * u + hr.range(-0.5, 0.5) * s * 1.2, ly = yb - hgt * (0.35 + 0.65 * u); g.beginPath(); g.ellipse(lx, ly, s * 0.32, s * 0.08, hr.range(-0.6, 0.6), 0, TAU); g.fill(); }
          g.strokeStyle = css(mixc(bd, ink.dark, 0.3)); g.lineWidth = Math.max(S.kw * 0.6, s * 0.035);
          for (var c2 = 0; c2 < 6; c2++) { var bx = cx + hr.range(-0.5, 0.5) * s; g.beginPath(); g.moveTo(bx, yb); g.quadraticCurveTo(bx, yb - hgt * 0.5, bx + lean * hgt, yb - hgt); g.stroke(); }
          g.fillStyle = css(bc);
          for (var q2 = 0; q2 < 18; q2++) { var u2 = hr(), lx2 = cx + lean * hgt * u2 + hr.range(-0.5, 0.5) * s, ly2 = yb - hgt * (0.45 + 0.55 * u2) - s * 0.05; g.beginPath(); g.ellipse(lx2, ly2, s * 0.26, s * 0.06, hr.range(-0.5, 0.5), 0, TAU); g.fill(); }
        }
      } else if (L.kind === 'cedar') {
        for (var cx3 = x0; cx3 < x1; cx3 += S.houseScale(at(L.r, cx3)) * hr.range(0.45, 0.75)) {
          if (!ok(cx3)) continue;
          var yb3 = at(L.r, cx3), s3 = S.houseScale(yb3), h3 = s3 * hr.range(1.8, 3.2);
          g.fillStyle = css(dc); spire(g, cx3, yb3, h3, h3 * 0.32, 0);
          g.strokeStyle = css(key); g.lineWidth = S.kw * 0.5; g.stroke();
          if (S.snow > 0.5) { g.fillStyle = css(lc); for (var sk = 0; sk < 3; sk++) { var sy = yb3 - h3 * (0.3 + sk * 0.22), sw = h3 * 0.12 * (1 - sk * 0.25); g.beginPath(); g.ellipse(cx3, sy, sw, h3 * 0.025, 0, Math.PI, TAU); g.fill(); } }
        }
      } else { // pollarded mulberry: stubby trunks with knuckled heads
        for (var cx4 = x0; cx4 < x1; cx4 += S.houseScale(at(L.r, cx4)) * hr.range(0.8, 1.3)) {
          if (!ok(cx4)) continue;
          var yb4 = at(L.r, cx4), s4 = S.houseScale(yb4), th = s4 * hr.range(0.7, 1.0), trunk = ink.atm(mixc(ink.wood, ink.dark, 0.3), depth);
          block(g, S, [cx4 - s4 * 0.08, yb4, cx4 + s4 * 0.08, yb4, cx4 + s4 * 0.1, yb4 - th, cx4 - s4 * 0.1, yb4 - th], trunk, key, S.kw * 0.6);
          g.fillStyle = css(trunk); g.beginPath(); g.ellipse(cx4, yb4 - th, s4 * 0.17, s4 * 0.1, 0, 0, TAU); g.fill();
          if (S.bare) { g.strokeStyle = css(trunk); g.lineWidth = Math.max(S.kw * 0.5, s4 * 0.02); for (var w = 0; w < 9; w++) { var a = -Math.PI / 2 + hr.range(-0.8, 0.8); g.beginPath(); g.moveTo(cx4, yb4 - th); g.lineTo(cx4 + Math.cos(a) * s4 * 0.7, yb4 - th + Math.sin(a) * s4 * 0.7); g.stroke(); } }
          else { // a fan of young shoots, leaves along them
            for (var w2 = 0; w2 < 7; w2++) {
              var a2 = -Math.PI / 2 + (w2 / 6 - 0.5) * 1.5 + hr.range(-0.1, 0.1), ln = s4 * hr.range(0.5, 0.8);
              var ex = cx4 + Math.cos(a2) * ln, ey = yb4 - th + Math.sin(a2) * ln;
              g.strokeStyle = css(trunk); g.lineWidth = Math.max(S.kw * 0.4, s4 * 0.015); g.beginPath(); g.moveTo(cx4, yb4 - th); g.lineTo(ex, ey); g.stroke();
              for (var lf = 1; lf <= 3; lf++) { var q = lf / 3.3; g.fillStyle = css(lf === 3 ? lc : dc); g.beginPath(); g.ellipse(cx4 + (ex - cx4) * q + (lf % 2 ? 1 : -1) * s4 * 0.05, yb4 - th + (ey - yb4 + th) * q, s4 * 0.08, s4 * 0.045, a2 + (lf % 2 ? 0.8 : -0.8), 0, TAU); g.fill(); }
            }
          }
        }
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
    var KW = Math.max(0.03, S.kw / s);
    var key = function () { g.strokeStyle = css(hk.dark); g.lineWidth = KW; g.lineJoin = 'round'; g.stroke(); };
    g.fillStyle = css(wallF); poly(g, [0, 0, w, 0, w, -hw, 0, -hw]); g.fill(); key();
    g.fillStyle = css(wallS); poly(g, [w, 0, w + ox, oy, w + ox, oy - hw, w, -hw]); g.fill(); key();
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
      g.fillStyle = css(roofF); poly(g, [FL[0], FL[1], FR[0], FR[1], RR[0], RR[1], RL[0], RL[1]]); g.fill(); key();
      g.fillStyle = css(roofS); poly(g, [FR[0], FR[1], BR[0], BR[1], RR[0], RR[1]]); g.fill(); key();
      if (S.dark) { g.strokeStyle = css(S.p.time === 'night' ? '#c3cde6' : mixc(S.ink.skyLow, '#ffffff', 0.2), 0.7); g.lineWidth = KW; g.beginPath(); g.moveTo(RL[0], RL[1] - KW); g.lineTo(RR[0], RR[1] - KW); g.lineTo(BR[0], BR[1] - KW); g.stroke(); }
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
      g.lineTo(RRg[0], RRg[1]); g.lineTo(RLg[0], RLg[1]); g.closePath(); g.fill(); key();
      if (S.dark) { g.strokeStyle = css(S.p.time === 'night' ? '#c3cde6' : mixc(S.ink.skyLow, '#ffffff', 0.2), 0.7); g.lineWidth = KW; g.beginPath(); g.moveTo(RLg[0], RLg[1] - KW); g.lineTo(RRg[0], RRg[1] - KW); g.stroke(); }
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
    drawAccent(g, S);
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
    g.strokeStyle = css(mixc(col, ink.dark, 0.55)); g.lineWidth = S.kw; g.beginPath(); for (var xk = -0.01; xk <= A + 0.01; xk += 0.004) g.lineTo(xk, S.bank(xk)); g.stroke();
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
    g.strokeStyle = css(ink.dark); g.lineWidth = S.kw; g.stroke();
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
    var i, px, py, rad, ang, d, k = clamp(r / 0.05, 1, 5), sk = 1 / Math.sqrt(k);
    g.fillStyle = css(dark);
    for (i = 0; i < 34 * k; i++) {
      ang = rr() * TAU; d = Math.sqrt(rr());
      px = x + Math.cos(ang) * d * r * 1.2; py = y + Math.sin(ang) * d * r * 0.62 - r * 0.05;
      rad = r * rr.range(0.11, 0.24) * sk;
      g.beginPath(); g.ellipse(px, py, rad * 1.25, rad * 0.8, 0, 0, TAU); g.fill();
    }
    g.fillStyle = css(light);
    for (i = 0; i < 30 * k; i++) {
      ang = Math.PI + rr() * Math.PI; d = Math.sqrt(rr());
      px = x + Math.cos(ang) * d * r * 1.1; py = y + Math.sin(ang) * d * r * 0.62 - r * 0.08;
      rad = r * rr.range(0.08, 0.18) * sk;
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
      var a = bez(P, 0.3), h = Math.max(0.075 * (a[1] - S.yH) / 0.35, 14 * S.px);
      var col = mixc(ink.dark, ink.wood, S.dark ? 0.05 : 0.15);
      figure(g, a[0], a[1], h, col, { hat: true, staff: true, pack: true });
      S.travellerAt = [a[0], a[1], h];
    }
    if (p.mourning) {
      var wc = mixc(ink.paper, ink.haze, S.dark ? 0.45 : 0.08);
      for (var i = 0; i < 6; i++) {
        var b = bez(P, 0.5 + i * 0.03), hh = Math.max(0.075 * (b[1] - S.yH) / 0.35, 13 * S.px);
        figure(g, b[0], b[1], hh, wc, { hat: false });
        if (i === 0 || i === 3) {
          g.strokeStyle = css(ink.dark); g.lineWidth = hh * 0.05;
          g.beginPath(); g.moveTo(b[0] + hh * 0.2, b[1]); g.lineTo(b[0] + hh * 0.2, b[1] - hh * 2.2); g.stroke();
          g.fillStyle = css(wc); g.fillRect(b[0] + hh * 0.2, b[1] - hh * 2.15, hh * 0.35, hh * 1.0);
        }
      }
    }
  }

  // ------------------------------------------------------------------ the near subject of an approach picture
  function drawForeSubject(g, S) {
    var ink = S.ink, p = S.p, rr = makeRng(S.seed, 'fore'), A = S.A, t = S.terrain;
    var kind = t === 'river' ? 'boat' : t === 'coast' ? 'rocks' : t === 'forest' ? 'stream' : t === 'mountain' ? 'shrine' : t === 'hill' ? 'fence' : (rr() < 0.5 ? 'shrine' : 'fence');
    var oppEdge = S.fx < A / 2 ? A : 0, road = S.roadAtBank;
    var x = lerp(road, oppEdge, rr.range(0.35, 0.6)), y = S.bank(x) + 0.012;
    var key = ink.dark, kw = S.kw * 1.2;
    if (kind === 'boat' && S.river) {
      var yb = 0.94, cx = S.riverC(yb) + S.riverW(yb) * rr.range(-0.2, 0.3), Lb = 0.34, hb = 0.04, tilt = rr.range(-0.06, 0.06);
      // reflection, hull, inner planks, a pole with a rope
      g.save(); g.translate(cx, yb); g.rotate(tilt);
      g.fillStyle = css(mixc(ink.water, ink.dark, 0.35), 0.6); g.fillRect(-Lb * 0.45, hb * 0.2, Lb * 0.9, hb * 0.5);
      block(g, S, [-Lb / 2, -hb, Lb / 2 + 0.03, -hb * 1.4, Lb * 0.42, 0, -Lb * 0.44, 0], mixc(ink.wood, ink.dark, S.dark ? 0.5 : 0.3), key, kw);
      block(g, S, [-Lb * 0.44, -hb * 0.95, Lb * 0.45, -hb * 1.25, Lb * 0.4, -hb * 0.7, -Lb * 0.4, -hb * 0.6], mixc(ink.wood, ink.paper, S.dark ? 0.05 : 0.3), key, kw * 0.7);
      g.strokeStyle = css(key); g.lineWidth = kw * 0.7; g.beginPath(); for (var k = 1; k < 5; k++) { var u = -Lb * 0.4 + k * Lb * 0.17; g.moveTo(u, -hb * 0.62); g.lineTo(u, -hb * 1.0); } g.stroke();
      if (S.snow > 0.5) block(g, S, [-Lb * 0.42, -hb * 0.98, Lb * 0.43, -hb * 1.28, Lb * 0.3, -hb * 1.1, -Lb * 0.3, -hb * 0.85], ink.snow, null);
      g.restore();
      g.strokeStyle = css(mixc(ink.wood, ink.dark, 0.4)); g.lineWidth = kw * 2.2; g.beginPath(); g.moveTo(cx - Lb * 0.6, yb + 0.03); g.lineTo(cx - Lb * 0.66, yb - 0.17); g.stroke();
      g.strokeStyle = css(key); g.lineWidth = kw * 0.6; g.beginPath(); g.moveTo(cx - Lb * 0.64, yb - 0.08); g.quadraticCurveTo(cx - Lb * 0.55, yb - 0.02, cx - Lb * 0.46, yb - hb); g.stroke();
      reeds(g, S, cx + (rr() < 0.5 ? -1 : 1) * Lb * 0.75, yb + 0.02, 0.18, rr);
      return;
    }
    if (kind === 'rocks' || kind === 'stream') {
      if (kind === 'stream') { // a shallow stream crossing the foreground
        var ys = rr.range(0.87, 0.91), top = [], bot = [], n = noise1(S.seed, 'stream');
        for (var sx = -0.02; sx <= A + 0.02; sx += 0.01) { top.push(sx, ys + 0.02 * (n(sx * 3) - 0.5)); bot.push(sx, ys + 0.045 + 0.02 * (n(sx * 3 + 9) - 0.5)); }
        var pts = top.slice(); for (var j = bot.length - 2; j >= 0; j -= 2) pts.push(bot[j], bot[j + 1]);
        block(g, S, pts, S.snow > 0.8 ? mixc(ink.skyMid, ink.snow, 0.4) : mixc(ink.skyLow, ink.skyMid, 0.4), key, kw);
        g.strokeStyle = css(mixc(ink.skyLow, ink.paper, 0.5), 0.8); g.lineWidth = kw * 0.7;
        for (var w = 0; w < 50; w++) { var wx = rr() * A, wy = ys + rr.range(0.012, 0.04); g.beginPath(); g.moveTo(wx, wy); g.quadraticCurveTo(wx + 0.01, wy - 0.004, wx + 0.025, wy); g.stroke(); }
        y = ys + 0.035;
      } else { y = 0.95; x = lerp(S.shoreX ? S.shoreX(0.95) : x, oppEdge, 0.45); }
      for (var r = 0; r < 6; r++) {
        var rx = x + rr.range(-0.22, 0.22), ry = y + rr.range(-0.01, 0.03), rw = rr.range(0.04, 0.11) * (kind === 'rocks' ? 1.3 : 1), rh = rw * rr.range(0.45, 0.8);
        var rc = S.snow > 0.5 ? mixc(ink.snowShade, ink.dark, 0.2) : mixc(ink.far, ink.dark, S.dark ? 0.55 : 0.4);
        var pts2 = [rx - rw, ry, rx - rw * 0.8, ry - rh * 0.7, rx - rw * 0.2, ry - rh, rx + rw * 0.6, ry - rh * 0.85, rx + rw, ry - rh * 0.2, rx + rw * 0.9, ry];
        block(g, S, pts2, rc, key, kw);
        block(g, S, [rx - rw * 0.75, ry - rh * 0.68, rx - rw * 0.2, ry - rh * 0.97, rx + rw * 0.55, ry - rh * 0.82, rx + rw * 0.1, ry - rh * 0.6], S.snow > 0.5 ? ink.snow : mixc(rc, ink.paper, 0.3), null);
        g.strokeStyle = css(mixc(ink.paper, ink.skyLow, 0.3), 0.85); g.lineWidth = kw * 0.8; g.beginPath(); g.moveTo(rx - rw * 1.2, ry + 0.003); g.quadraticCurveTo(rx, ry + 0.008, rx + rw * 1.2, ry + 0.002); g.stroke();
      }
      if (kind === 'stream') reeds(g, S, x + 0.28, y, 0.14, rr);
      return;
    }
    if (kind === 'shrine') { // a roadside shrine and a stone marker
      var sx2 = road + (road < oppEdge ? 1 : -1) * rr.range(0.1, 0.16), sy2 = S.bank(sx2) + 0.03, k2 = 0.16;
      var stone = S.snow > 0.5 ? mixc(ink.snowShade, ink.dark, 0.2) : mixc(ink.plaster, ink.dark, 0.4), wood = mixc(ink.wood, ink.dark, S.dark ? 0.4 : 0.15);
      block(g, S, [sx2 - k2 * 0.45, sy2, sx2 + k2 * 0.45, sy2, sx2 + k2 * 0.4, sy2 - k2 * 0.25, sx2 - k2 * 0.4, sy2 - k2 * 0.25], stone, key, kw);
      block(g, S, [sx2 - k2 * 0.3, sy2 - k2 * 0.25, sx2 + k2 * 0.3, sy2 - k2 * 0.25, sx2 + k2 * 0.3, sy2 - k2 * 0.75, sx2 - k2 * 0.3, sy2 - k2 * 0.75], wood, key, kw);
      block(g, S, [sx2 - k2 * 0.18, sy2 - k2 * 0.3, sx2 + k2 * 0.18, sy2 - k2 * 0.3, sx2 + k2 * 0.18, sy2 - k2 * 0.68, sx2 - k2 * 0.18, sy2 - k2 * 0.68], S.dark ? mixc(ink.light, '#fff1c9', 0.3) : mixc(key, wood, 0.3), null);
      block(g, S, [sx2 - k2 * 0.55, sy2 - k2 * 0.72, sx2 + k2 * 0.55, sy2 - k2 * 0.72, sx2 + k2 * 0.05, sy2 - k2 * 1.05, sx2 - k2 * 0.05, sy2 - k2 * 1.05], S.snow > 0.5 ? ink.snow : mixc(ink.tile, ink.dark, 0.2), key, kw);
      g.fillStyle = css(ink.land('#c9452f')); g.fillRect(sx2 - k2 * 0.1, sy2 - k2 * 0.66, k2 * 0.2, k2 * 0.12);   // a red cloth offering
      var mx = sx2 + (road < oppEdge ? 1 : -1) * k2 * 0.9;
      block(g, S, [mx - k2 * 0.12, sy2 + 0.004, mx + k2 * 0.12, sy2 + 0.004, mx + k2 * 0.12, sy2 - k2 * 1.25, mx, sy2 - k2 * 1.35, mx - k2 * 0.12, sy2 - k2 * 1.25], stone, key, kw);
      g.strokeStyle = css(mixc(stone, key, 0.5)); g.lineWidth = kw * 0.8; g.beginPath(); for (var c = 0; c < 4; c++) { var cy = sy2 - k2 * (1.1 - c * 0.22); g.moveTo(mx - k2 * 0.04, cy); g.lineTo(mx + k2 * 0.04, cy + k2 * 0.05); } g.stroke();
      if (S.snow > 0.5) { g.fillStyle = css(ink.snow); g.beginPath(); g.ellipse(mx, sy2 - k2 * 1.3, k2 * 0.14, k2 * 0.05, 0, Math.PI, TAU); g.fill(); }
      return;
    }
    // fence and a persimmon tree
    var fx0 = x - 0.32, fx1 = x + 0.32, bam = S.dark ? mixc(ink.field, ink.dark, 0.6) : mixc(ink.field, ink.thatch, 0.5);
    var tx = x + rr.range(-0.12, 0.12), ty = S.bank(tx) + 0.03, th = 0.42;
    var trunk = mixc(ink.dark, ink.wood, S.dark ? 0.1 : 0.3), rr2 = makeRng(S.seed, 'kaki');
    g.fillStyle = css(trunk); taper(g, tx, ty, tx - 0.03, ty - th * 0.5, tx + 0.01, ty - th, 0.022, 0.01); g.strokeStyle = css(key); g.lineWidth = kw; g.stroke();
    var tips = [];
    (function br(x0, y0, len, ang, w, d) {
      var x1 = x0 + Math.sin(ang) * len, y1 = y0 - Math.cos(ang) * len;
      g.strokeStyle = css(trunk); g.lineWidth = w; g.lineCap = 'round'; g.beginPath(); g.moveTo(x0, y0); g.quadraticCurveTo((x0 + x1) / 2 + len * 0.15, (y0 + y1) / 2, x1, y1); g.stroke();
      if (d === 0) { tips.push([x1, y1]); return; }
      for (var i = 0; i < 2 + (rr2() < 0.4 ? 1 : 0); i++) br(x1, y1, len * rr2.range(0.6, 0.78), ang + rr2.range(-0.8, 0.8), w * 0.65, d - 1);
    })(tx + 0.01, ty - th, 0.1, rr2.range(-0.3, 0.3), 0.008, 4);
    var leaves = !S.bare && p.season !== 'winter';
    if (leaves) { var lc = p.season === 'autumn' ? mixc(ink.bloom, ink.field, 0.4) : ink.tree2; g.fillStyle = css(mixc(lc, ink.dark, S.dark ? 0.5 : 0.15)); tips.forEach(function (tp) { for (var q = 0; q < 3; q++) { g.beginPath(); g.ellipse(tp[0] + rr2.range(-0.02, 0.02), tp[1] + rr2.range(-0.012, 0.012), 0.016, 0.008, rr2.range(-1, 1), 0, TAU); g.fill(); } }); }
    if (p.season === 'autumn' || (p.season === 'winter' && p.month <= 12)) { // the fruit, left on the bare branches
      var fc = ink.land('#e0702c'); tips.forEach(function (tp, i) { if (i % 2) return; g.fillStyle = css(S.dark ? mixc(fc, ink.dark, 0.35) : fc); g.beginPath(); g.arc(tp[0], tp[1] + 0.008, 0.009, 0, TAU); g.fill(); g.strokeStyle = css(key); g.lineWidth = kw * 0.5; g.stroke(); if (S.snow > 0.5) { g.fillStyle = css(ink.snow); g.beginPath(); g.arc(tp[0], tp[1] + 0.002, 0.004, Math.PI, TAU); g.fill(); } });
    }
    // the fence: posts and three rails of split bamboo
    for (var fxp = fx0; fxp <= fx1; fxp += 0.06) { var fy = S.bank(fxp) + 0.04; block(g, S, [fxp - 0.006, fy, fxp + 0.006, fy, fxp + 0.006, fy - 0.15, fxp - 0.006, fy - 0.15], bam, key, kw * 0.7); }
    for (var rl = 0; rl < 3; rl++) { g.strokeStyle = css(key); g.lineWidth = kw * 2.4; g.beginPath(); for (var fx2 = fx0 - 0.01; fx2 <= fx1 + 0.01; fx2 += 0.01) g.lineTo(fx2, S.bank(fx2) + 0.04 - 0.035 - rl * 0.045); g.stroke(); g.strokeStyle = css(bam); g.lineWidth = kw * 1.4; g.stroke(); }
  }
  function reeds(g, S, x, y, h, rr) {
    var ink = S.ink, c = S.bare ? mixc(ink.field, ink.thatch, 0.4) : mixc(ink.tree2, ink.field, S.gold ? 0.6 : 0.2);
    if (S.dark) c = mixc(c, ink.dark, 0.55);
    g.strokeStyle = css(c); g.lineCap = 'round';
    for (var i = 0; i < 26; i++) {
      var bx = x + rr.range(-0.05, 0.05), hh = h * rr.range(0.5, 1), lean = rr.range(-0.03, 0.03) + S.wind * 0.02;
      g.lineWidth = rr.range(0.0012, 0.0024); g.beginPath(); g.moveTo(bx, y); g.quadraticCurveTo(bx, y - hh * 0.6, bx + lean, y - hh); g.stroke();
      if (i % 4 === 0) { g.fillStyle = css(mixc(c, ink.wood, 0.5)); g.beginPath(); g.ellipse(bx + lean, y - hh - 0.008, 0.0025, 0.01, lean * 5, 0, TAU); g.fill(); }
    }
  }
  // a vertical accent near the village: twin cedars, a fire-watch tower, or a tall pine
  function drawAccent(g, S) {
    var ink = S.ink, a = S.accent; if (!a || a === 'none' || !S.houses.length) return;
    var rr = makeRng(S.seed, 'accent'), hs = S.houses, minX = 9, maxX = -9, minY = 9;
    hs.forEach(function (h) { minX = Math.min(minX, h.x); maxX = Math.max(maxX, h.x); minY = Math.min(minY, h.y); });
    var x = rr() < 0.5 ? minX - 0.02 : maxX + 0.02, y = minY + 0.012, s = S.houseScale(y), key = ink.dark;
    var dc = ink.atm(mixc(ink.tree, ink.dark, 0.35), 0.15);
    if (a === 'cedars') { g.fillStyle = css(dc); spire(g, x, y, s * 5.5, s * 1.4, 0); g.strokeStyle = css(key); g.lineWidth = S.kw * 0.6; g.stroke(); spire(g, x + s * 0.9, y + 0.004, s * 4.4, s * 1.2, 0); g.stroke(); }
    else if (a === 'pine') { var tr = mixc(ink.dark, ink.wood, 0.3); g.fillStyle = css(tr); taper(g, x, y, x + s * 0.5, y - s * 2.5, x + s * 0.2, y - s * 4.5, s * 0.25, s * 0.1); [[0.2, 4.6, 1.3], [0.9, 3.6, 0.9], [-0.5, 3.2, 0.8]].forEach(function (q) { pinePad(g, x + s * q[0], y - s * q[1], s * q[2], dc, mixc(ink.tree, ink.tree2, 0.4), S.snow > 0.5 ? ink.snow : null, rr); }); }
    else { // fire-watch tower: four legs, a platform, a little roof, a bell
      var w = s * 0.55, h = s * 4.2, wood = ink.atm(mixc(ink.wood, ink.dark, 0.2), 0.1);
      g.strokeStyle = css(wood); g.lineWidth = Math.max(S.kw * 1.2, s * 0.06); g.beginPath();
      g.moveTo(x - w, y); g.lineTo(x - w * 0.5, y - h); g.moveTo(x + w, y); g.lineTo(x + w * 0.5, y - h);
      for (var k = 1; k < 6; k++) { var yy = y - h * k / 6, ww = lerp(w, w * 0.5, k / 6); g.moveTo(x - ww, yy); g.lineTo(x + ww, yy); }
      for (var k2 = 0; k2 < 5; k2++) { var ya = y - h * k2 / 6, yb = y - h * (k2 + 1) / 6, wa = lerp(w, w * 0.5, k2 / 6), wb = lerp(w, w * 0.5, (k2 + 1) / 6); g.moveTo(x - wa, ya); g.lineTo(x + wb, yb); }
      g.stroke();
      block(g, S, [x - w * 0.9, y - h + s * 0.1, x + w * 0.9, y - h + s * 0.1, x + w * 0.9, y - h - s * 0.05, x - w * 0.9, y - h - s * 0.05], wood, key, S.kw * 0.6);
      block(g, S, [x - w * 1.1, y - h - s * 0.55, x + w * 1.1, y - h - s * 0.55, x, y - h - s * 1.0], S.snow > 0.5 ? ink.snow : ink.atm(ink.tile, 0.1), key, S.kw * 0.6);
      g.fillStyle = css(mixc(ink.dark, '#8a6a3a', 0.4)); g.beginPath(); g.arc(x, y - h - s * 0.3, s * 0.12, 0, TAU); g.fill();
    }
  }

  function drawFront(g, S) {
    drawFramingTree(g, S);
    drawGrasses(g, S);
    drawForeSubject(g, S);
    drawFigures(g, S);
  }

  // ------------------------------------------------------------------ live layers (tick)
  function drawLights(g, S, t) {
    var ink = S.ink, p = S.p, glow = TIMES[p.time].glow;
    if (glow <= 0 && !p.fire && !p.festival) return;
    var L = S.lights;
    for (var i = 0; i < L.length; i++) {
      var l = L[i], f = 0.88 + 0.12 * Math.sin(t * 3.1 + l.ph) * Math.sin(t * 1.7 + l.ph * 2);
      var cx = l.x + l.w / 2, cy = l.y + l.h / 2, R = l.s * 0.8;
      g.fillStyle = css(ink.light, 0.13 * glow * f); g.beginPath(); g.arc(cx, cy, R, 0, TAU); g.fill();   // one halo wash
      var lw = Math.max(l.w, 2.2 * S.px), lh = Math.max(l.h, 1.8 * S.px);
      g.fillStyle = css(mixc(ink.light, '#fff3d0', 0.3), clamp(glow * 1.2, 0, 1) * f);
      g.fillRect(cx - lw / 2, cy - lh / 2, lw, lh);
      g.fillStyle = css(ink.dark, 0.6 * glow); g.fillRect(cx - lw * 0.03, cy - lh / 2, Math.max(lw * 0.06, 0.5 * S.px), lh); // the lattice
      if (S.river || S.shore) { // reflection, if over water
        var ry = S.vy + (S.vy - l.y) * 0.3 + 0.03;
        if (S.water(cx, ry)) { g.fillStyle = css(ink.light, 0.35 * glow * f); g.fillRect(cx - l.w * 0.3, ry, l.w * 0.6, l.s * 0.6); }
      }
    }
    if (S.travellerAt && p.time === 'night') { // the traveller's lantern
      var T = S.travellerAt, lx = T[0] - T[2] * 0.2, ly = T[1] - T[2] * 0.35;
      g.fillStyle = css(ink.light, 0.18); g.beginPath(); g.arc(lx, ly, T[2] * 0.6, 0, TAU); g.fill();
      g.fillStyle = css(mixc(ink.light, '#fff1c9', 0.4)); g.beginPath(); g.ellipse(lx, ly, Math.max(T[2] * 0.07, 1.5 * S.px), Math.max(T[2] * 0.1, 2 * S.px), 0, 0, TAU); g.fill();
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
    var ink = S.ink, s = Math.max(F.s, 7 * S.px), x = F.x, y = F.y;
    var night = S.dark;
    // the glow: two flat washes
    var R = s * (night ? 7 : 3);
    g.fillStyle = css('#ff8a3a', night ? 0.14 : 0.07); g.beginPath(); g.ellipse(x, y + s * 0.5, R * 0.9, R * 0.5, 0, 0, TAU); g.fill();
    g.fillStyle = css('#ff8a3a', night ? 0.16 : 0.08); g.beginPath(); g.ellipse(x, y + s * 0.5, R * 0.45, R * 0.3, 0, 0, TAU); g.fill();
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
    var p = S.p; if (!p.festival || S.shot !== 'approach') return;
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
      var n = Math.max(3, Math.round(Math.abs(bx - ax) / Math.max(0.008, 6 * S.px)));
      for (var k = 1; k < n; k++) {
        var u = k / n, x = lerp(ax, bx, u), y = lerp(ay, by, u) + 4 * sag * u * (1 - u), r = Math.max(a.s * 0.2, 2.2 * S.px);
        if (lit) {
          g.fillStyle = css(warm, 0.14); g.beginPath(); g.arc(x, y + r, r * 3, 0, TAU); g.fill();
          g.fillStyle = css(k % 3 ? warm : mixc(red, warm, 0.4), 0.95);
        } else g.fillStyle = css(red);
        g.beginPath(); g.ellipse(x, y + r, r * 0.8, r, 0, 0, TAU); g.fill();
      }
    }
    // the bonfire before the village
    var bx2 = S.roadEnd[0] - S.side * 0.03, by2 = S.roadEnd[1] + 0.012, s = Math.max(S.houseScale(by2), 8 * S.px);
    if (lit) {
      var R = Math.max(s * 5, 14 * S.px);
      g.fillStyle = css('#ffb050', 0.16); g.beginPath(); g.ellipse(bx2, by2, R, R * 0.5, 0, 0, TAU); g.fill();
      g.fillStyle = css('#ffb050', 0.2); g.beginPath(); g.ellipse(bx2, by2, R * 0.5, R * 0.25, 0, 0, TAU); g.fill();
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
      r = Math.max(r, 1.1 * S.px);
      g.fillStyle = css('#e9f78f', 0.16 * on); g.beginPath(); g.arc(x, y, r * 3.5, 0, TAU); g.fill();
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

  // ======================================================================== eye-level shots
  // A tiny projective world in metres: x across, y up, z away from the eye. Buildings are boxes with
  // roofs, drawn as cut blocks: each face a flat ink, registered a hair off its carved key line.
  function P3(S, x, y, z) { var c = S.cam; z = Math.max(z, 0.3); return [c.vpx + (x - c.cx) * c.F / z, c.yE - (y - c.ey) * c.F / z]; }
  function depthK(S, z) {
    var k = { clear: 0.55, cloud: 0.7, rain: 0.95, snow: 1.1, mist: 1.6, drought: 0.8, storm: 1.0 }[S.p.weather];
    return clamp((z - 6) / 70, 0, 1) * k;
  }
  function W3(b, u, v, w) { return [b.ox + b.U[0] * u + b.W[0] * w, v, b.oz + b.U[1] * u + b.W[1] * w]; }
  function face(S, b, pts, n) {
    var a = W3(b, pts[0][0], pts[0][1], pts[0][2]);
    var nx = b.U[0] * n[0] + b.W[0] * n[2], ny = n[1], nz = b.U[1] * n[0] + b.W[1] * n[2];
    var c = S.cam;
    if (nx * (c.cx - a[0]) + ny * (c.ey - a[1]) + nz * (0 - a[2]) <= 0) return null;
    return proj(S, b, pts);
  }
  function proj(S, b, pts) {
    var out = [];
    for (var i = 0; i < pts.length; i++) { var w = W3(b, pts[i][0], pts[i][1], pts[i][2]), s = P3(S, w[0], w[1], w[2]); out.push(s[0], s[1]); }
    return out;
  }
  function fq(S, b, u0, u1, v0, v1, w) { w = w == null ? -0.03 : w; return proj(S, b, [[u0, v0, w], [u1, v0, w], [u1, v1, w], [u0, v1, w]]); }
  function block(g, S, pts, col, key, lw) {
    g.save(); g.translate(S.reg[0], S.reg[1]); poly(g, pts); g.fillStyle = css(col); g.fill(); g.restore();
    if (key) { poly(g, pts); g.strokeStyle = css(key); g.lineWidth = lw || S.kw; g.lineJoin = 'round'; g.stroke(); }
  }
  function seg3(g, S, b, a, c) { var p = proj(S, b, [a, c]); g.moveTo(p[0], p[1]); g.lineTo(p[2], p[3]); }
  function pxlen(S, z) { return S.cam.F / Math.max(z, 0.3); }   // screen units per metre at depth z

  // a person at eye level. kinds: walk, carry, broom, child, bundle, lantern, umbrella, mourner, bucket, door, sit
  function person(g, S, x, y, h, col, kind, rr, t) {
    var w = h * 0.3, ink = S.ink;
    g.fillStyle = css(col); g.strokeStyle = css(col); g.lineCap = 'round';
    if (kind === 'child') { h *= 0.66; w = h * 0.32; }
    var step = rr.range(-1, 1) * w * 0.25;
    if (kind === 'sit') {
      poly(g, [x - w * 0.6, y - h * 0.05, x + w * 0.7, y - h * 0.05, x + w * 0.35, y - h * 0.5, x - w * 0.35, y - h * 0.5]); g.fill();
      g.beginPath(); g.arc(x, y - h * 0.58, h * 0.085, 0, TAU); g.fill();
      return;
    }
    // robe, widening to the hem, with a sleeve
    poly(g, [x - w * 0.58 + step, y, x + w * 0.58 + step, y, x + w * 0.42, y - h * 0.62, x + w * 0.3, y - h * 0.8, x - w * 0.3, y - h * 0.8, x - w * 0.45, y - h * 0.62]); g.fill();
    g.beginPath(); g.ellipse(x - w * 0.42, y - h * 0.6, w * 0.22, h * 0.14, 0.3, 0, TAU); g.fill();
    // head and hair / hat
    g.beginPath(); g.arc(x, y - h * 0.88, h * 0.085, 0, TAU); g.fill();
    if (kind === 'walk' && rr() < 0.4) { poly(g, [x - w * 0.9, y - h * 0.86, x + w * 0.9, y - h * 0.86, x, y - h * 1.04]); g.fill(); }
    else { g.beginPath(); g.arc(x + h * 0.02, y - h * 0.97, h * 0.045, 0, TAU); g.fill(); }
    // a sash: the second block
    if (kind !== 'mourner') { g.fillStyle = css(mixc(col, ink.paper, S.dark ? 0.12 : 0.28)); g.fillRect(x - w * 0.42, y - h * 0.56, w * 0.84, h * 0.06); g.fillStyle = css(col); }
    g.lineWidth = Math.max(h * 0.03, S.kw);
    if (kind === 'carry') {
      g.beginPath(); g.moveTo(x - w * 2.2, y - h * 0.78); g.lineTo(x + w * 2.2, y - h * 0.8); g.stroke();
      [-1, 1].forEach(function (sd) {
        var bx = x + sd * w * 2.05;
        g.beginPath(); g.moveTo(bx, y - h * 0.79); g.lineTo(bx, y - h * 0.4); g.stroke();
        poly(g, [bx - w * 0.5, y - h * 0.42, bx + w * 0.5, y - h * 0.42, bx + w * 0.38, y - h * 0.15, bx - w * 0.38, y - h * 0.15]); g.fill();
      });
    } else if (kind === 'broom') {
      g.beginPath(); g.moveTo(x + w * 0.4, y - h * 0.65); g.lineTo(x + w * 1.6, y - h * 0.02); g.stroke();
      poly(g, [x + w * 1.35, y - h * 0.1, x + w * 2.2, y, x + w * 1.4, y]); g.fill();
    } else if (kind === 'bundle') {
      g.beginPath(); g.ellipse(x - w * 0.35, y - h * 0.66, w * 0.7, h * 0.2, -0.2, 0, TAU); g.fill();
    } else if (kind === 'bucket') {
      poly(g, [x + w * 0.6, y - h * 0.45, x + w * 1.2, y - h * 0.45, x + w * 1.1, y - h * 0.22, x + w * 0.7, y - h * 0.22]); g.fill();
    } else if (kind === 'umbrella') {
      var uc = ink.land(rr() < 0.5 ? '#b8452e' : '#c9a24e');
      g.fillStyle = css(uc);
      g.beginPath(); g.moveTo(x - w * 2, y - h * 0.98); g.quadraticCurveTo(x, y - h * 1.45, x + w * 2, y - h * 0.98); g.closePath(); g.fill();
      g.strokeStyle = css(mixc(uc, ink.dark, 0.5)); g.lineWidth = Math.max(h * 0.012, S.kw * 0.6);
      for (var k = -2; k <= 2; k++) { g.beginPath(); g.moveTo(x, y - h * 1.24); g.lineTo(x + k * w * 0.95, y - h * 0.99); g.stroke(); }
      g.strokeStyle = css(col); g.lineWidth = Math.max(h * 0.02, S.kw); g.beginPath(); g.moveTo(x, y - h * 1.24); g.lineTo(x, y - h * 0.6); g.stroke();
    } else if (kind === 'lantern') {
      g.beginPath(); g.moveTo(x + w * 0.4, y - h * 0.55); g.lineTo(x + w * 1.3, y - h * 0.7); g.stroke();
      var lc = S.dark ? mixc(ink.light, '#fff1c9', 0.35) : ink.land('#d9573a');
      if (S.dark) { g.fillStyle = css(ink.light, 0.18); g.beginPath(); g.arc(x + w * 1.3, y - h * 0.5, h * 0.35, 0, TAU); g.fill(); }
      g.fillStyle = css(lc); g.beginPath(); g.ellipse(x + w * 1.3, y - h * 0.52, w * 0.32, h * 0.1, 0, 0, TAU); g.fill();
    }
    if (kind === 'mourner') { // a white head cloth and a banner pole sometimes
      g.fillStyle = css(mixc(col, ink.paper, 0.4)); g.beginPath(); g.arc(x, y - h * 0.9, h * 0.1, Math.PI, TAU); g.fill();
    }
  }

  function colsFor(S, b) {
    var ink = S.ink, dk = depthK(S, b.z0 + 2), A_ = function (c) { return ink.atm(c, dk); };
    var rr = makeRng(b.seedv, 'col');
    var kura = b.type === 'kura';
    var wall = A_(kura ? ink.plaster : (rr() < 0.25 ? mixc(ink.wood, ink.plaster, 0.22) : ink.wood));
    var o = { dk: dk, A_: A_ };
    o.wall = wall;
    o.wallEnd = mixc(wall, A_(ink.dark), kura ? 0.22 : 0.3);
    o.plasterEnd = mixc(A_(ink.plaster), A_(ink.dark), S.p.time === 'night' ? 0.15 : 0.22);
    o.timber = mixc(A_(ink.wood), A_(ink.dark), 0.35);
    o.snowy = S.snow > 0.5;
    o.roof = o.snowy ? A_(ink.snow) : A_(b.type === 'minka' ? ink.thatch : ink.tile);
    o.roofSide = o.snowy ? A_(ink.snowShade) : mixc(o.roof, A_(ink.dark), 0.32);
    o.key = A_(mixc(ink.dark, ink.wood, 0.12));
    o.dark = A_(ink.dark);
    o.paper = A_(mixc(ink.plaster, ink.haze, 0.15));
    o.lit = mixc(ink.light, '#fff1c9', S.p.time === 'night' ? 0.3 : 0.45);
    o.rim = S.p.time === 'night' ? mixc('#c9d4ec', ink.skyMid, 0.2) : mixc(ink.skyLow, ink.paper, 0.3);
    o.kw = S.kw * clamp(7 / (b.z0 + 2), 0.55, 1.7);
    return o;
  }

  function drawBld(g, S, b) {
    var ink = S.ink, p = S.p, c = colsFor(S, b), rr = makeRng(b.seedv, 'b');
    var L = b.L, D = b.D, H = b.H, R = b.R, o = b.o, ey = H - 0.12, f;
    // end walls (and gables)
    var ends = [[0, -1], [L, 1]];
    ends.forEach(function (e) {
      var u = e[0];
      if ((f = face(S, b, [[u, 0, 0], [u, 0, D], [u, H, D], [u, H, 0]], [e[1], 0, 0]))) {
        if (b.type !== 'kura') { // exposed timber frame with plaster between
          block(g, S, f, c.plasterEnd, c.key, c.kw);
          if (makeRng(b.seedv, 'wb')() < 0.8) { // charred cedar weatherboard on the lower wall
            var wb = mixc(c.timber, c.dark, 0.35);
            block(g, S, proj(S, b, [[u, 0, 0], [u, 0, D], [u, H * 0.42, D], [u, H * 0.42, 0]]), wb, c.key, c.kw);
            g.strokeStyle = css(mixc(wb, c.wall, 0.25)); g.lineWidth = c.kw * 0.7; g.beginPath();
            for (var pv = 0.16; pv < H * 0.42; pv += 0.17) seg3(g, S, b, [u, pv, 0], [u, pv, D]);
            g.stroke();
          }
          g.strokeStyle = css(c.timber); g.lineCap = 'butt';
          g.lineWidth = c.kw * 2.6; g.beginPath();
          for (var w = 0; w <= D + 0.01; w += D / Math.max(2, Math.round(D / 1.8))) seg3(g, S, b, [u, 0, w], [u, H, w]);
          g.stroke();
          g.lineWidth = c.kw * 2; g.beginPath();
          seg3(g, S, b, [u, H * 0.42, 0], [u, H * 0.42, D]); seg3(g, S, b, [u, H - 0.05, 0], [u, H - 0.05, D]);
          g.stroke();
          // a small window and a hung tool or basket, made from the seed
          var er = makeRng(b.seedv, 'end' + u);
          if (er() < 0.7) { var wz = er.range(0.4, D - 1.5); block(g, S, proj(S, b, [[u, 1.05, wz], [u, 1.05, wz + 0.9], [u, 1.75, wz + 0.9], [u, 1.75, wz]]), S.dark && er() < 0.6 ? c.lit : c.paper, c.key, c.kw); g.strokeStyle = css(c.timber); g.lineWidth = c.kw * 0.6; g.beginPath(); for (var lz = wz + 0.12; lz < wz + 0.9; lz += 0.13) seg3(g, S, b, [u, 1.05, lz], [u, 1.75, lz]); g.stroke(); }
          if (er() < 0.5) { var hz = er.range(0.5, D - 1); block(g, S, proj(S, b, [[u, 1.2, hz], [u, 1.2, hz + 0.6], [u, 1.6, hz + 0.5], [u, 1.6, hz + 0.1]]), mixc(c.timber, ink.paper, 0.3), c.key, c.kw * 0.8); }
        } else block(g, S, f, c.wallEnd, c.key, c.kw);
        if (b.type === 'kura') { g.fillStyle = css(c.dark); poly(g, proj(S, b, [[u, 0, 0], [u, 0, D], [u, 0.8, D], [u, 0.8, 0]])); g.fill(); }
      }
      if (!b.hip && (f = face(S, b, [[u, ey, -0.02], [u, ey, D + 0.02], [u, H + R, D / 2]], [e[1], 0, 0]))) block(g, S, f, c.wallEnd, c.key, c.kw);
    });
    // the street face
    if ((f = face(S, b, [[0, 0, 0], [L, 0, 0], [L, H, 0], [0, H, 0]], [0, 0, -1]))) {
      block(g, S, f, c.wall, c.key, c.kw);
      facadeDetails(g, S, b, c);
    }
    // under the eaves
    if ((f = face(S, b, [[-o, ey, -o], [L + o, ey, -o], [L + o, ey, 0], [-o, ey, 0]], [0, -1, 0]))) {
      block(g, S, f, mixc(c.dark, c.wall, 0.2), null);
      g.strokeStyle = css(mixc(c.dark, c.wall, 0.4)); g.lineWidth = c.kw * 0.6; g.beginPath();
      for (var ru = -o + 0.25; ru < L + o; ru += 0.45) seg3(g, S, b, [ru, ey, -o], [ru, ey, 0]);
      g.stroke();
    }
    // roof
    var hi = b.hip ? Math.min(L / 2 - 0.3, D / 2 + o) : 0, top = H + R;
    var FR = [[-o, ey, -o], [L + o, ey, -o], [L + o - hi, top, D / 2], [-o + hi, top, D / 2]];
    var BK = [[L + o, ey, D + o], [-o, ey, D + o], [-o + hi, top, D / 2], [L + o - hi, top, D / 2]];
    if ((f = face(S, b, BK, [0, D / 2 + o, R + 0.12]))) block(g, S, f, c.roofSide, c.key, c.kw);
    if (b.hip) {
      if ((f = face(S, b, [[-o, ey, D + o], [-o, ey, -o], [-o + hi, top, D / 2]], [-(R + 0.12), hi, 0]))) block(g, S, f, c.roofSide, c.key, c.kw);
      if ((f = face(S, b, [[L + o, ey, -o], [L + o, ey, D + o], [L + o - hi, top, D / 2]], [R + 0.12, hi, 0]))) block(g, S, f, c.roofSide, c.key, c.kw);
    }
    var ff = face(S, b, FR, [0, D / 2 + o, -(R + 0.12)]);
    if (ff) {
      block(g, S, ff, c.roof, c.key, c.kw);
      // carved texture: thatch combing or tile courses
      g.save(); poly(g, ff); g.clip();
      if (!c.snowy) {
        g.strokeStyle = css(mixc(c.roof, c.dark, 0.3), 0.55); g.lineWidth = c.kw * 0.55; g.beginPath();
        if (b.type === 'minka') {
          for (var k = 0; k <= 40; k++) { var uu = lerp(-o, L + o, k / 40); seg3(g, S, b, [uu, ey, -o], [lerp(-o + hi, L + o - hi, k / 40), top, D / 2]); }
        } else {
          for (var q = 1; q < 9; q++) { var t = q / 9; seg3(g, S, b, [lerp(-o, -o + hi, t), lerp(ey, top, t), lerp(-o, D / 2, t)], [lerp(L + o, L + o - hi, t), lerp(ey, top, t), lerp(-o, D / 2, t)]); }
          for (var q2 = 0; q2 <= 30; q2++) { var uu2 = lerp(-o, L + o, q2 / 30); seg3(g, S, b, [uu2, ey, -o], [uu2, top, D / 2]); }
        }
        g.stroke();
      } else { // snow: soft blue shadow along the eave, a lip of snow over it
        g.fillStyle = css(c.roofSide, 0.6); poly(g, proj(S, b, [[-o, ey, -o], [L + o, ey, -o], [L + o, ey + 0.35, -o + 0.5], [-o, ey + 0.35, -o + 0.5]])); g.fill();
      }
      g.restore();
      // the eave edge, the ridge
      g.lineCap = 'round';
      var eL = proj(S, b, [[-o, ey, -o], [L + o, ey, -o]]);
      g.strokeStyle = css(c.snowy ? c.roof : mixc(c.roof, c.dark, 0.45)); g.lineWidth = c.kw * (c.snowy ? 3.2 : 2.2);
      g.beginPath(); g.moveTo(eL[0], eL[1]); g.lineTo(eL[2], eL[3]); g.stroke();
      if (c.snowy) { g.strokeStyle = css(c.dark, 0.7); g.lineWidth = c.kw; g.beginPath(); g.moveTo(eL[0], eL[1] + c.kw * 2.2); g.lineTo(eL[2], eL[3] + c.kw * 2.2); g.stroke(); }
      var rp = proj(S, b, [[-o + hi - (b.hip ? 0.2 : 0), top, D / 2], [L + o - hi + (b.hip ? 0.2 : 0), top, D / 2]]);
      g.strokeStyle = css(c.snowy ? c.roof : mixc(c.roof, c.dark, 0.6)); g.lineWidth = c.kw * 4;
      g.beginPath(); g.moveTo(rp[0], rp[1]); g.lineTo(rp[2], rp[3]); g.stroke();
      if (S.dark) { // moonlit or skylit rim on the upper edges
        g.strokeStyle = css(c.rim, S.p.time === 'night' ? 0.75 : 0.55); g.lineWidth = c.kw * 1.1;
        g.beginPath(); g.moveTo(rp[0], rp[1] - c.kw * 2); g.lineTo(rp[2], rp[3] - c.kw * 2); g.stroke();
        g.beginPath(); g.moveTo(eL[0], eL[1] - c.kw * 1.2); g.lineTo(eL[2], eL[3] - c.kw * 1.2); g.stroke();
      }
    }
    if (b.two) { // pent roof over the shop floor
      var pv = 2.75;
      if ((f = face(S, b, [[-0.15, pv - 0.35, -1.0], [L + 0.15, pv - 0.35, -1.0], [L + 0.15, pv, 0], [-0.15, pv, 0]], [0, 1, -0.35]))) {
        block(g, S, f, c.roof, c.key, c.kw);
        if (!c.snowy) { g.strokeStyle = css(mixc(c.roof, c.dark, 0.3), 0.5); g.lineWidth = c.kw * 0.5; g.beginPath(); for (var pq = 0; pq <= 24; pq++) { var pu = lerp(-0.15, L + 0.15, pq / 24); seg3(g, S, b, [pu, pv - 0.35, -1.0], [pu, pv, 0]); } g.stroke(); }
      }
    }
    b.ridgeTop = P3(S, W3(b, L * 0.3, top, D / 2)[0], top, W3(b, L * 0.3, top, D / 2)[2]);
  }

  // bays along the street face: doors, lattice windows, shutters, a shop front
  function facadeDetails(g, S, b, c) {
    var p = S.p, ink = S.ink, rr = makeRng(b.seedv, 'fd'), L = b.L, H = b.two ? 2.6 : b.H, kw = c.kw;
    var litP = { dawn: 0.2, day: 0, dusk: 0.65, night: 0.8 }[p.time] * (p.shortage ? 0.3 : 1);
    if (p.festival && S.dark) litP = 1;
    b.spills = [];
    if (b.type === 'kura') {
      // namako skirt: dark tiles with a white lattice
      var sk = fq(S, b, 0, L, 0, 0.9); block(g, S, sk, c.dark, null);
      g.strokeStyle = css(c.paper, 0.75); g.lineWidth = kw * 0.6; g.beginPath();
      for (var d = -1; d < L + 1; d += 0.35) { seg3(g, S, b, [d, 0, -0.04], [d + 0.9, 0.9, -0.04]); seg3(g, S, b, [d + 0.9, 0, -0.04], [d, 0.9, -0.04]); }
      g.stroke();
      var wu = L * 0.5; block(g, S, fq(S, b, wu - 0.35, wu + 0.35, b.H - 1.3, b.H - 0.7), c.dark, c.key, kw);
      return;
    }
    var u = rr.range(0.2, 0.6), doorDone = false;
    while (u < L - 0.8) {
      var kind, bw;
      var roll = rr();
      if (!doorDone && (roll < 0.4 || u > L * 0.5)) { kind = b.shop ? 'shop' : 'door'; doorDone = true; }
      else kind = roll < 0.75 ? 'lattice' : roll < 0.9 ? 'shutter' : 'plain';
      bw = kind === 'shop' ? Math.min(L - u - 0.5, rr.range(2.6, 3.8)) : kind === 'door' ? 1.6 : rr.range(1.4, 2.4);
      if (bw < 0.8) break;
      var lit = rr() < litP;
      if (kind === 'door' || kind === 'shop') {
        var dh = kind === 'shop' ? 2.1 : 1.85;
        var open = rr() < 0.75;
        var inner = lit ? c.lit : mixc(c.dark, c.wall, 0.15);
        block(g, S, fq(S, b, u, u + bw, 0, dh), inner, c.key, kw);
        if (lit) b.spills.push([u, u + bw, 1]);
        if (kind === 'shop') { // goods on low shelves, a counter
          block(g, S, fq(S, b, u, u + bw, 0, 0.55, -0.05), mixc(ink.wood, c.dark, 0.2), c.key, kw);
          var goods = [ink.land('#c9853f'), ink.land('#7d8e5a'), ink.land('#b8452e'), c.paper];
          for (var gI = 0; gI < Math.floor(bw / 0.3); gI++) { var gu = u + 0.15 + gI * 0.3; block(g, S, fq(S, b, gu, gu + 0.22, 0.55, 0.55 + rr.range(0.12, 0.3), -0.06), goods[gI % 4], c.key, kw * 0.6); }
          // awning cloth over the front
          var aw = proj(S, b, [[u - 0.1, 2.15, -0.02], [u + bw + 0.1, 2.15, -0.02], [u + bw + 0.1, 1.75, -1.1], [u - 0.1, 1.75, -1.1]]);
          var awc = ink.atm(ink.land(rr() < 0.5 ? '#3d5876' : '#a8553a'), c.dk);
          block(g, S, aw, awc, c.key, kw);
          g.strokeStyle = css(mixc(awc, ink.paper, 0.35), 0.8); g.lineWidth = kw * 0.8; g.beginPath();
          for (var st = u + 0.4; st < u + bw; st += 0.5) seg3(g, S, b, [st, 2.15, -0.02], [st, 1.75, -1.1]);
          g.stroke();
          // a hanging sign board
          block(g, S, fq(S, b, u + bw * 0.4, u + bw * 0.4 + 0.35, 2.3, 3.0, -0.6), mixc(ink.wood, c.dark, 0.1), c.key, kw);
        } else {
          if (!lit && open && !S.dark) { // noren: a split cloth over the doorway
            var nc = ink.atm(ink.land(rr() < 0.6 ? '#33496a' : '#e9e2cf'), c.dk);
            block(g, S, fq(S, b, u + 0.05, u + bw - 0.05, dh - 0.75, dh, -0.05), nc, c.key, kw);
            g.strokeStyle = css(c.key); g.lineWidth = kw * 0.7; g.beginPath();
            for (var ns = 1; ns < 3; ns++) seg3(g, S, b, [u + bw * ns / 3, dh - 0.75, -0.05], [u + bw * ns / 3, dh - 0.2, -0.05]);
            g.stroke();
          } else if (!open) { // closed sliding doors: lattice
            g.strokeStyle = css(mixc(c.dark, c.wall, 0.3)); g.lineWidth = kw * 0.6; g.beginPath();
            for (var ls = u + 0.1; ls < u + bw; ls += 0.12) seg3(g, S, b, [ls, 0, -0.04], [ls, dh, -0.04]);
            seg3(g, S, b, [u, dh * 0.5, -0.04], [u + bw, dh * 0.5, -0.04]);
            g.stroke();
          }
          if (lit && open && rr() < 0.6 && b !== S.home) { // someone stands in the light
            var pz = W3(b, u + bw * 0.5, 0, 0.6), pp = P3(S, pz[0], 0, pz[2]);
            person(g, S, pp[0], pp[1], 1.55 * pxlen(S, pz[2]), mixc(c.dark, ink.wood, 0.2), 'door', rr, 0);
          }
          // a lantern by the door
          if (rr() < 0.5) {
            var lz = W3(b, u + bw + 0.25, 2.0, -0.25), lp = P3(S, lz[0], lz[1], lz[2]), lr = 0.16 * pxlen(S, lz[2]);
            var lcol = S.dark && lit ? c.lit : ink.atm(ink.paper, c.dk);
            if (S.dark && lit) { g.fillStyle = css(ink.light, 0.16); g.beginPath(); g.arc(lp[0], lp[1], lr * 5, 0, TAU); g.fill(); }
            g.fillStyle = css(lcol); g.beginPath(); g.ellipse(lp[0], lp[1], lr * 0.75, lr, 0, 0, TAU); g.fill();
            g.strokeStyle = css(c.key); g.lineWidth = kw * 0.7; g.stroke();
            g.fillStyle = css(c.dark); g.fillRect(lp[0] - lr * 0.5, lp[1] - lr * 1.15, lr, lr * 0.25); g.fillRect(lp[0] - lr * 0.5, lp[1] + lr * 0.9, lr, lr * 0.25);
          }
        }
      } else if (kind === 'lattice') {
        var v0 = 0.75, v1 = Math.min(1.95, H - 0.35);
        block(g, S, fq(S, b, u, u + bw, v0, v1), lit ? c.lit : c.paper, c.key, kw);
        g.strokeStyle = css(lit ? mixc(c.dark, ink.wood, 0.4) : mixc(ink.wood, c.dark, 0.25)); g.lineWidth = kw * (lit ? 0.75 : 0.65); g.beginPath();
        for (var lu = u + 0.08; lu < u + bw; lu += 0.1) seg3(g, S, b, [lu, v0, -0.05], [lu, v1, -0.05]);
        seg3(g, S, b, [u, (v0 + v1) / 2, -0.05], [u + bw, (v0 + v1) / 2, -0.05]);
        g.stroke();
        
        // under the window: firewood or a planter
        if (rr() < 0.45) drawWoodpile(g, S, b, u + 0.1, Math.min(u + bw - 0.1, u + 1.8), c);
      } else if (kind === 'shutter') {
        block(g, S, fq(S, b, u, u + bw, 0.1, Math.min(2.0, H - 0.3)), mixc(ink.wood, c.dark, 0.15), c.key, kw);
        g.strokeStyle = css(mixc(ink.wood, c.dark, 0.45)); g.lineWidth = kw * 0.55; g.beginPath();
        for (var su = u + 0.45; su < u + bw; su += 0.45) seg3(g, S, b, [su, 0.1, -0.04], [su, Math.min(2.0, H - 0.3), -0.04]);
        g.stroke();
      } else if (rr() < 0.6) drawWoodpile(g, S, b, u + 0.1, u + bw - 0.1, c);
      u += bw + rr.range(0.25, 0.6);
    }
    if (b.two) { // upper storey: a slatted window
      block(g, S, fq(S, b, L * 0.15, L * 0.85, 3.4, 4.4), mixc(c.wall, c.dark, 0.1), c.key, kw);
      g.strokeStyle = css(c.dark); g.lineWidth = kw * 0.7; g.beginPath();
      for (var mu = L * 0.15 + 0.12; mu < L * 0.85; mu += 0.16) seg3(g, S, b, [mu, 3.4, -0.04], [mu, 4.4, -0.04]);
      g.stroke();
      if (S.dark && rr() < litP) { g.fillStyle = css(c.lit, 0.55); poly(g, fq(S, b, L * 0.15, L * 0.85, 3.4, 4.4, -0.02)); g.fill(); }
    }
    // things for the season and the event
    if (p.season === 'autumn' && rr() < 0.5 && !S.bare) { // strings of drying persimmons under the eave
      g.fillStyle = css(ink.land('#d9682b'));
      for (var ps = 0; ps < 5; ps++) {
        var pu2 = L * (0.15 + ps * 0.12);
        for (var pk = 0; pk < 6; pk++) { var pw = W3(b, pu2, b.H - 0.35 - pk * 0.17, -0.35), pp2 = P3(S, pw[0], pw[1], pw[2]); g.beginPath(); g.arc(pp2[0], pp2[1], 0.065 * pxlen(S, pw[2]), 0, TAU); g.fill(); }
      }
    }
    if (p.harvest) { // sheaves hung on the wall to dry
      var straw = ink.atm(ink.land('#c9a04e'), c.dk);
      for (var hs = 0; hs < 6; hs++) { var hu = L * 0.2 + hs * 0.45; if (hu > L - 0.3) break; block(g, S, proj(S, b, [[hu, 2.1, -0.12], [hu + 0.3, 2.1, -0.12], [hu + 0.22, 1.2, -0.12], [hu + 0.08, 1.2, -0.12]]), straw, c.key, kw * 0.7); }
    }
  }
  function drawWoodpile(g, S, b, u0, u1, c) {
    var ink = S.ink, hgt = 1.0, dep = 0.45;
    var wood = ink.atm(ink.land('#9a7650'), c.dk);
    var topF = proj(S, b, [[u0, hgt, -dep], [u1, hgt, -dep], [u1, hgt, -0.03], [u0, hgt, -0.03]]);
    var front = fq(S, b, u0, u1, 0, hgt, -dep);
    block(g, S, front, mixc(wood, c.dark, 0.25), c.key, c.kw);
    if (S.snow > 0.5) block(g, S, topF, c.roof, c.key, c.kw); else block(g, S, topF, wood, c.key, c.kw);
    // log ends on the end facing us
    var endU = b.U[1] > 0 ? u0 : u1;
    var ends = face(S, b, [[endU, 0, -dep], [endU, 0, -0.03], [endU, hgt, -0.03], [endU, hgt, -dep]], [b.U[1] > 0 ? -1 : 1, 0, 0]);
    if (ends) {
      block(g, S, ends, wood, c.key, c.kw);
      g.fillStyle = css(mixc(wood, ink.paper, 0.3)); g.strokeStyle = css(mixc(wood, c.dark, 0.4)); g.lineWidth = c.kw * 0.5;
      for (var v = 0.1; v < hgt; v += 0.16) for (var w = -dep + 0.08; w < -0.05; w += 0.16) {
        var e = proj(S, b, [[endU, v, w]]), r = 0.065 * pxlen(S, W3(b, endU, v, w)[2]);
        g.beginPath(); g.arc(e[0], e[1], r, 0, TAU); g.fill(); g.stroke();
      }
    }
    g.strokeStyle = css(mixc(wood, c.dark, 0.45)); g.lineWidth = c.kw * 0.5; g.beginPath();
    for (var vv = 0.16; vv < hgt; vv += 0.16) seg3(g, S, b, [u0, vv, -dep - 0.01], [u1, vv, -dep - 0.01]);
    g.stroke();
  }

  // a tree of the place's species standing at (x, z) in metres
  function tree3(g, S, x, z, hgt, sp) {
    var ink = S.ink, p = S.p, base = P3(S, x, 0, z), k = pxlen(S, z), h = hgt * k, rr = makeRng(S.seed, 't3' + Math.round(x * 10) + ':' + Math.round(z * 10));
    var dk = depthK(S, z), A_ = function (c) { return ink.atm(c, dk); };
    var trunk = A_(mixc(ink.dark, ink.wood, 0.35)), fol = A_(mixc(ink.tree, ink.dark, S.dark ? 0.35 : 0.15)), fol2 = A_(mixc(ink.tree, ink.tree2, 0.55));
    var key = A_(ink.dark);
    if (sp === 'cedar' || (sp === 'pine' && rr() < 0.3 && false)) {
      g.fillStyle = css(trunk); g.fillRect(base[0] - h * 0.02, base[1] - h * 0.4, h * 0.04, h * 0.4);
      g.fillStyle = css(fol); spire(g, base[0], base[1] - h * 0.15, h * 0.9, h * 0.3, 0);
      if (S.snow > 0.5) { g.fillStyle = css(A_(ink.snow)); for (var s = 0; s < 6; s++) { var yy = base[1] - h * (0.25 + s * 0.11), ww = h * 0.12 * (1.1 - s * 0.15); g.beginPath(); g.ellipse(base[0], yy, ww, h * 0.012, 0, Math.PI, TAU); g.fill(); } }
      return;
    }
    // trunk with a lean, and the crown of the species
    var tx = base[0] + rr.range(-0.15, 0.15) * h, ty = base[1] - h * 0.55;
    g.fillStyle = css(trunk); taper(g, base[0], base[1], lerp(base[0], tx, 0.3), lerp(base[1], ty, 0.6), tx, ty, h * 0.07, h * 0.03);
    g.strokeStyle = css(key); g.lineWidth = S.kw * 0.7;
    if (S.bare && sp !== 'pine') { bareTree(g, tx, ty + h * 0.1, h * 0.9, trunk, rr, h * 0.02); return; }
    if (sp === 'pine') {
      var pp = [];
      for (var i = 0; i < 4; i++) { var py = ty + h * 0.12 - i * h * 0.13, px = tx + (i % 2 ? 1 : -1) * h * rr.range(0.1, 0.22) * (1 - i * 0.2); g.fillStyle = css(trunk); taper(g, lerp(tx, base[0], 0.1 - i * 0.03), py + h * 0.03, lerp(tx, px, 0.5), py, px, py - h * 0.02, h * 0.03, h * 0.01); pp.push([px, py - h * 0.02, h * rr.range(0.16, 0.24) * (1 - i * 0.12)]); }
      pp.forEach(function (q) { pinePad(g, q[0], q[1], q[2], fol, fol2, S.snow > 0.5 ? A_(ink.snow) : null, rr); });
      return;
    }
    if (sp === 'willow') {
      g.strokeStyle = css(fol2); g.lineWidth = Math.max(S.kw * 0.7, h * 0.006);
      for (var w = 0; w < 40; w++) { var wx = tx + rr.range(-0.35, 0.35) * h, wy = ty - h * rr.range(0, 0.25), L = h * rr.range(0.3, 0.7); g.beginPath(); g.moveTo(wx, wy); g.quadraticCurveTo(wx + h * 0.02, wy + L * 0.5, wx + S.wind * h * 0.04, wy + L); g.stroke(); }
      return;
    }
    var cl = sp === 'cherry' ? (S.blossom ? mixc(ink.bloom, ink.paper, 0.2) : p.season === 'autumn' ? mixc(ink.bloom, ink.field, 0.5) : ink.tree2) : (p.season === 'autumn' ? ink.bloom : ink.tree2);
    cl = A_(cl);
    lacyCrown(g, tx, ty - h * 0.08, h * 0.32, mixc(cl, ink.dark, S.dark ? 0.5 : 0.3), cl, trunk, rr);
  }

  // a limb of the place's tree reaching into the frame from the top corner
  function cornerBranch(g, S) {
    var ink = S.ink, p = S.p, rr = makeRng(S.seed, 'corner'), A = S.A, sp = S.species;
    var sideR = S.cornerSide > 0, x0 = sideR ? A + 0.02 : -0.02, dir = sideR ? -1 : 1;
    var trunk = mixc(ink.dark, ink.wood, S.dark ? 0.12 : 0.3);
    var fol = mixc(ink.tree, ink.dark, S.dark ? 0.4 : 0.22), fol2 = mixc(ink.tree, ink.tree2, 0.5);
    var y0 = sp === 'willow' ? -0.06 : rr.range(0.02, 0.1), len = rr.range(0.3, 0.45);
    var ex = x0 + dir * len, ey = y0 + rr.range(0.0, 0.1);
    g.fillStyle = css(trunk);
    if (sp !== 'willow') taper(g, x0, y0 - 0.03, lerp(x0, ex, 0.5), y0 + 0.06, ex, ey, 0.035, 0.006);
    g.strokeStyle = css(ink.dark); g.lineWidth = S.kw;
    var pads = [];
    for (var i = 0; i < 5 && sp !== 'willow'; i++) { var t = 0.25 + i * 0.18, px = lerp(x0, ex, t), py = lerp(y0 + 0.03, ey, t) + rr.range(-0.02, 0.03); pads.push([px + dir * 0.04, py + 0.03, rr.range(0.05, 0.08)]); g.fillStyle = css(trunk); taper(g, px, py + 0.01, px + dir * 0.02, py + 0.04, px + dir * rr.range(0.03, 0.07), py + rr.range(0.02, 0.07), 0.008, 0.002); }
    if (sp === 'pine' || sp === 'cedar') pads.forEach(function (pd) { pinePad(g, pd[0], pd[1] + 0.012, pd[2] * 1.2, fol, fol2, S.snow > 0.5 ? ink.snow : null, rr); });
    else if (sp === 'willow') {
      g.strokeStyle = css(S.bare ? mixc(ink.thatch, ink.field, 0.4) : mixc(ink.tree2, ink.field, p.season === 'spring' ? 0.4 : 0.1)); g.lineWidth = 0.0018;
      for (var k = 0; k < 70; k++) { var sx = x0 + dir * rr.range(0, len * 1.1), st = -0.02, L = rr.range(0.12, 0.45) * (S.bare ? 0.6 : 1) * (1 - Math.abs(sx - x0) / (len * 1.3)); g.lineWidth = rr.range(0.0012, 0.0024); g.beginPath(); g.moveTo(sx, st); g.quadraticCurveTo(sx, st + L * 0.6, sx + S.wind * 0.02, st + L); g.stroke(); }
    } else if (S.bare) pads.forEach(function (pd) { bareTree(g, pd[0], pd[1] + 0.05, pd[2] * 1.6, trunk, rr, 0.0025); });
    else {
      var cl = sp === 'cherry' ? (S.blossom ? mixc(ink.bloom, ink.paper, 0.2) : p.season === 'autumn' ? mixc(ink.bloom, ink.field, 0.5) : ink.tree2) : (p.season === 'autumn' ? ink.bloom : ink.tree2);
      pads.forEach(function (pd) { lacyCrown(g, pd[0], pd[1] + 0.02, pd[2], mixc(cl, ink.dark, S.dark ? 0.5 : 0.28), cl, trunk, rr); });
    }
  }

  function laneGround(g, S, hw, zEnd) {
    var ink = S.ink, p = S.p, A = S.A, rr = makeRng(S.seed, 'lane');
    var snowy = S.snow > 0.5;
    // ground beyond and between the houses
    var gc = snowy ? ink.snow : mixc(ink.near, ink.dark, 0.12);
    g.fillStyle = css(gc); g.fillRect(-0.1, S.cam.yE - 0.002, A + 0.2, 1.2 - S.cam.yE);
    // the lane
    var road = snowy ? mixc(ink.snow, ink.snowShade, 0.25) : S.dark ? mixc(ink.road, ink.near, 0.3) : ink.road;
    var pts = [].concat(P3(S, -hw, 0, zEnd), P3(S, hw, 0, zEnd), P3(S, hw, 0, 0.8), P3(S, -hw, 0, 0.8));
    g.fillStyle = css(road); poly(g, pts); g.fill();
    // a stone gutter along one side
    var gs = rr() < 0.5 ? -1 : 1, gx = gs * (hw - 0.35);
    var gut = [].concat(P3(S, gx, 0, zEnd), P3(S, gx + gs * 0.3, 0, zEnd), P3(S, gx + gs * 0.3, 0, 0.8), P3(S, gx, 0, 0.8));
    g.fillStyle = css(snowy ? mixc(ink.snowShade, ink.dark, 0.2) : mixc(ink.skyMid, ink.near, 0.45)); poly(g, gut); g.fill();
    g.strokeStyle = css(mixc(ink.dark, road, 0.3)); g.lineWidth = S.kw * 0.9; poly(g, gut); g.stroke();
    S.gutterX = gx + gs * 0.15;
    // texture: packed earth strokes / ruts / footprints, denser near
    g.strokeStyle = css(mixc(road, ink.dark, snowy ? 0.12 : 0.18), 0.7); g.lineCap = 'round';
    for (var i = 0; i < 260; i++) {
      var z = 1 + Math.pow(rr(), 1.8) * (zEnd - 1), x = rr.range(-hw, hw) * 0.9, l = rr.range(0.15, 0.5);
      var a = P3(S, x, 0, z), b = P3(S, x + l, 0, z);
      g.lineWidth = Math.max(S.kw * 0.5, 0.012 * pxlen(S, z)); g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(b[0], b[1]); g.stroke();
    }
    if (snowy) [-0.7, 0.7].forEach(function (rx) {
      g.strokeStyle = css(ink.snowShade); g.lineWidth = S.kw * 1.2; g.beginPath();
      for (var z = 1; z < zEnd; z += 0.5) { var q = P3(S, rx + Math.sin(z * 0.2) * 0.2, 0, z); g.lineTo(q[0], q[1]); }
      g.stroke();
    });
    if (p.weather === 'rain' || p.weather === 'storm') { // puddles mirror the sky
      for (var k = 0; k < 10; k++) {
        var pz = rr.range(2, 18), px = rr.range(-hw, hw) * 0.8, c0 = P3(S, px, 0, pz), r0 = rr.range(0.4, 1.1) * pxlen(S, pz);
        g.fillStyle = css(mixc(ink.skyLow, ink.skyMid, 0.4)); g.beginPath(); g.ellipse(c0[0], c0[1], r0, r0 * 0.12 * (1 + 3 / pz), 0, 0, TAU); g.fill();
      }
    }
  }

  // the view beyond the end of the lane: far land or the sea
  function beyond(g, S) {
    var ink = S.ink, A = S.A, yE = S.cam.yE;
    if (S.terrain === 'coast' || S.terrain === 'river') {
      var gr = g.createLinearGradient(0, yE, 0, yE + 0.08);
      gr.addColorStop(0, css(mixc(ink.skyLow, ink.haze, 0.3))); gr.addColorStop(1, css(mixc(ink.water, ink.skyMid, 0.4)));
      g.fillStyle = gr; g.fillRect(0, yE, A, 0.08);
      g.strokeStyle = css(mixc(ink.skyLow, ink.paper, 0.4), 0.6); g.lineWidth = S.kw * 0.7;
      var rr = makeRng(S.seed, 'by');
      for (var i = 0; i < 30; i++) { var y = yE + Math.pow(rr(), 1.5) * 0.08, x = rr() * A; g.beginPath(); g.moveTo(x, y); g.lineTo(x + 0.01 + (y - yE) * 0.5, y); g.stroke(); }
    } else {
      g.fillStyle = css(mixc(ink.atm(ink.mid, 0.6), ink.near, 0.3)); g.fillRect(0, yE, A, 0.1);
    }
  }

  function streetPlan(S) {
    var p = S.p, r = makeRng(S.seed, 'street'), A = S.A, town = p.kind === 'town';
    var hw = r.range(1.9, 2.5) * (town ? 1.15 : 1);
    S.cam = { cx: r.range(-0.6, 0.6), ey: 2.1, F: 0.5, vpx: A * (0.5 + r.range(-0.1, 0.1)), yE: r.range(0.42, 0.48) };
    if (S.terrain === 'mountain') S.cam.vpx = clamp(S.peakX, A * 0.36, A * 0.64);
    S.hw = hw; S.zEnd = town ? r.range(55, 70) : p.kind === 'hamlet' ? r.range(22, 30) : r.range(35, 48);
    var types = S.houses.map(function (h) { return h.type; });
    var bl = [], gaps = [], ti = 0;
    S.nearSide = r() < 0.5 ? -1 : 1;
    S.cornerSide = -S.nearSide;
    [-1, 1].forEach(function (side) {
      var z = side === S.nearSide ? r.range(3.2, 4.4) : r.range(4.5, 6.5);
      if (side !== S.nearSide) gaps.push({ side: side, z0: 1, z1: z, near: true });
      while (z < S.zEnd) {
        if (z > 6 && r() < (p.kind === 'hamlet' ? 0.4 : 0.22)) { var gl = r.range(2.5, 6); gaps.push({ side: side, z0: z, z1: z + gl }); z += gl; continue; }
        var t = types[ti++ % types.length];
        if (z < 6 && t === 'kura') t = 'gable';
        var L = t === 'kura' ? r.range(4, 5.5) : r.range(6, 10.5);
        var two = town && t !== 'minka' && r() < 0.65;
        var b = {
          ox: side * (hw + r.range(0, 0.5)), oz: z, U: [0, 1], W: [side, 0], L: L, D: r.range(6, 8.5),
          H: t === 'kura' ? 4.4 : two ? 5.0 : r.range(2.5, 2.9), R: t === 'minka' ? r.range(3.0, 3.8) : t === 'kura' ? 1.4 : r.range(1.7, 2.2),
          o: t === 'minka' ? 0.95 : 0.75, type: t, hip: t === 'minka', two: two, side: side, seedv: r() * 1e9 | 0, z0: z, z1: z + L,
          shop: (town || p.kind === 'village') && t !== 'kura' && r() < (town ? 0.5 : 0.25)
        };
        bl.push(b);
        z += L + r.range(0.4, 1.4);
      }
    });
    S.blds = bl; S.gaps = gaps;
    // the landmark at the end of the lane: the town's tower, or the place's tree
    S.endMark = town ? 'tower' : 'tree';
    S.lights = []; S.smokes = []; S.vy = S.cam.yE; S.yH = S.cam.yE;
  }

  function drawStreet(g, S) {
    var ink = S.ink, p = S.p, A = S.A, rr = makeRng(S.seed, 'stdraw'), hw = S.hw, zEnd = S.zEnd;
    drawSky(g, S);
    drawRanges(g, S);
    beyond(g, S);
    laneGround(g, S, hw, zEnd);
    if (p.time === 'day' && (p.weather === 'clear' || p.weather === 'drought')) laneShadows(g, S);
    // drawables, far to near
    var items = [];
    S.blds.forEach(function (b) { items.push({ z: b.z0, f: function () { drawBld(g, S, b); afterBld(g, S, b); } }); });
    // gaps: a garden wall and a tree, or a glimpse down an alley
    S.gaps.forEach(function (q) {
      var gz = (q.z0 + q.z1) / 2;
      items.push({ z: q.z0 + 0.01, f: function () {
        var x = q.side * (hw + rr.range(2.5, 5));
        tree3(g, S, x, gz + rr.range(0, 2), rr.range(5, 9), rr() < 0.6 ? S.species : (S.terrain === 'forest' || S.terrain === 'mountain' ? 'cedar' : 'maple'));
        if (!q.near) gardenWall(g, S, q.side * (hw + 0.4), q.z0, q.z1); else nearGarden(g, S, q.side, q.z1);
      } });
    });
    // the landmark at the end
    items.push({ z: zEnd + 4, f: function () {
      if (S.endMark === 'tower') towerAt(g, S, rr.range(-1, 1), zEnd + 4);
      else tree3(g, S, (rr() < 0.5 ? -1 : 1) * rr.range(1, 3), zEnd + 2, rr.range(9, 13), S.species);
    } });
    // a well near the open side
    if (rr() < 0.7) { var wz = rr.range(4, 7); items.push({ z: wz, f: function () { wellAt(g, S, -S.nearSide * (hw - 0.9), wz); } }); }
    // people
    peoplePlan(S, rr).forEach(function (q) { items.push({ z: q.z, f: function () { var a = P3(S, q.x, 0, q.z); person(g, S, a[0], a[1], q.h * pxlen(S, q.z), q.col, q.kind, makeRng(q.seed, 'p'), 0); if (q.banner) banner(g, S, a, q); } }); });
    // festival strings across the lane
    if (p.festival) for (var fz = 5; fz < Math.min(zEnd, 40); fz += rr.range(6, 10)) (function (z) { items.push({ z: z - 0.05, f: function () { lanternString(g, S, z); } }); })(fz);
    items.sort(function (a, b) { return b.z - a.z; });
    items.forEach(function (it) { it.f(); });
    // warm light spilling onto the lane
    S.blds.forEach(function (b) { (b.spills || []).forEach(function (sp) { spill(g, S, b, sp); }); });
    if (p.fire) { var fb = S.blds.filter(function (b) { return b.z0 > 9 && b.z0 < 25; })[0] || S.blds[S.blds.length - 1]; if (fb) { var tp = P3(S, W3(fb, fb.L / 2, 0, 0)[0], fb.H + fb.R, fb.z0 + fb.L / 2); S.fireAt = { x: tp[0], y: tp[1] + 0.01, s: 1.6 * pxlen(S, fb.z0 + fb.L / 2), base: tp[1] + 0.1 }; } }
  }
  function afterBld(g, S, b) {
    var p = S.p;
    if (b.ridgeTop && makeRng(b.seedv, 'sm')() < (p.shortage ? 0.1 : p.time === 'night' ? 0.2 : 0.35)) S.smokes.push({ x: b.ridgeTop[0], y: b.ridgeTop[1], s: 0.8 * pxlen(S, b.z0 + b.L / 2), ph: b.seedv % 50 });
  }
  function spill(g, S, b, sp) {
    var ink = S.ink, a = S.snow > 0.5 ? 0.32 : 0.22, reach = 1.6 * sp[2];
    var pts = proj(S, b, [[sp[0], 0, -0.05], [sp[1], 0, -0.05], [sp[1] + 0.5, 0, -reach], [sp[0] - 0.5, 0, -reach]]);
    g.fillStyle = css(ink.light, a * (S.p.time === 'night' ? 1 : 0.7)); poly(g, pts); g.fill();
  }
  // long cast shadows of the eaves lying across the lane: flat cool blocks
  function laneShadows(g, S) {
    var ink = S.ink, sh = mixc(ink.road, ink.skyTop, 0.35), sd = S.sunSide || (makeRng(S.seed, 'sun')() < 0.5 ? -1 : 1);
    g.fillStyle = css(sh, 0.55);
    S.blds.forEach(function (b) {
      if (b.side !== sd) return;
      var reach = b.H * 0.55 + 0.4, x0 = b.ox, x1 = b.ox - b.side * reach;
      poly(g, [].concat(P3(S, x0, 0, b.z0 - 0.6), P3(S, x0, 0, b.z1 + 0.6), P3(S, x1, 0, b.z1 + 0.2), P3(S, x1, 0, b.z0 - 0.2))); g.fill();
    });
  }
  // the open near side: a low hedge, a barrel, a stone lantern, grass
  function nearGarden(g, S, side, zTo) {
    var ink = S.ink, rr = makeRng(S.seed, 'ng'), x = side * (S.hw + 0.5);
    stoneLantern(g, S, side * (S.hw + 0.4), rr.range(3.2, 4.2));
    barrel(g, S, side * (S.hw - 0.2), rr.range(2.4, 3.0));
    // clipped hedge along the lane edge
    var hc = mixc(ink.tree, ink.dark, S.dark ? 0.4 : 0.2), hl = mixc(ink.tree, ink.tree2, 0.5);
    if (S.snow > 0.5) hl = ink.snow;
    var a = P3(S, x, 0, zTo), b = P3(S, x, 0, 1.2), at = P3(S, x, 0.9, zTo), bt = P3(S, x, 0.9, 1.2);
    var pts = [a[0], a[1], b[0], b[1], bt[0], bt[1], at[0], at[1]];
    block(g, S, pts, hc, ink.dark, S.kw);
    var c2 = [at[0], at[1], bt[0], bt[1], bt[0] + (b[0] - bt[0]) * 0.0, bt[1] + (b[1] - bt[1]) * 0.25, at[0], at[1] + (a[1] - at[1]) * 0.25];
    block(g, S, c2, hl, null);
    g.strokeStyle = css(mixc(hc, ink.dark, 0.4)); g.lineWidth = S.kw * 0.6; g.beginPath();
    for (var z = 1.4; z < zTo; z += 0.35) { var q = P3(S, x, 0.1, z), q2 = P3(S, x, 0.75, z); g.moveTo(q[0], q[1]); g.lineTo(q2[0] + (q2[0] - q[0]) * 0.1, q2[1]); }
    g.stroke();
  }
  function stoneLantern(g, S, x, z) {
    var ink = S.ink, k = pxlen(S, z), b = P3(S, x, 0, z), st = S.snow > 0.5 ? mixc(ink.snowShade, ink.dark, 0.25) : mixc(ink.plaster, ink.dark, 0.4), key = ink.dark, kw = S.kw;
    var X = b[0], Y = b[1];
    block(g, S, [X - 0.3 * k, Y, X + 0.3 * k, Y, X + 0.25 * k, Y - 0.15 * k, X - 0.25 * k, Y - 0.15 * k], st, key, kw);
    block(g, S, [X - 0.08 * k, Y - 0.15 * k, X + 0.08 * k, Y - 0.15 * k, X + 0.08 * k, Y - 0.85 * k, X - 0.08 * k, Y - 0.85 * k], st, key, kw);
    block(g, S, [X - 0.25 * k, Y - 0.85 * k, X + 0.25 * k, Y - 0.85 * k, X + 0.25 * k, Y - 0.95 * k, X - 0.25 * k, Y - 0.95 * k], st, key, kw);
    var lit = S.dark;
    block(g, S, [X - 0.18 * k, Y - 0.95 * k, X + 0.18 * k, Y - 0.95 * k, X + 0.18 * k, Y - 1.3 * k, X - 0.18 * k, Y - 1.3 * k], st, key, kw);
    block(g, S, [X - 0.1 * k, Y - 1.0 * k, X + 0.1 * k, Y - 1.0 * k, X + 0.1 * k, Y - 1.22 * k, X - 0.1 * k, Y - 1.22 * k], lit ? mixc(ink.light, '#fff1c9', 0.3) : key, null);
    if (lit) { g.fillStyle = css(ink.light, 0.15); g.beginPath(); g.arc(X, Y - 1.1 * k, 0.6 * k, 0, TAU); g.fill(); }
    block(g, S, [X - 0.42 * k, Y - 1.28 * k, X + 0.42 * k, Y - 1.28 * k, X + 0.15 * k, Y - 1.55 * k, X - 0.15 * k, Y - 1.55 * k], S.snow > 0.5 ? ink.snow : st, key, kw);
    block(g, S, [X - 0.05 * k, Y - 1.55 * k, X + 0.05 * k, Y - 1.55 * k, X, Y - 1.68 * k], st, key, kw);
  }
  function barrel(g, S, x, z) {
    var ink = S.ink, k = pxlen(S, z), b = P3(S, x, 0, z), X = b[0], Y = b[1], r = 0.32 * k, h = 0.75 * k;
    var wood = mixc(ink.wood, ink.paper, 0.15), key = ink.dark;
    block(g, S, [X - r, Y, X + r, Y, X + r * 1.05, Y - h * 0.5, X + r, Y - h, X - r, Y - h, X - r * 1.05, Y - h * 0.5], wood, key, S.kw);
    g.strokeStyle = css(key); g.lineWidth = S.kw * 0.8; g.beginPath(); g.moveTo(X - r, Y - h * 0.25); g.lineTo(X + r, Y - h * 0.25); g.moveTo(X - r, Y - h * 0.78); g.lineTo(X + r, Y - h * 0.78); g.stroke();
    g.fillStyle = css(S.snow > 0.5 ? ink.snow : mixc(ink.water, ink.dark, 0.3)); g.beginPath(); g.ellipse(X, Y - h, r, r * 0.25, 0, 0, TAU); g.fill(); g.stroke();
  }
  function gardenWall(g, S, x, z0, z1) {
    var ink = S.ink, dk = depthK(S, z0), A_ = function (c) { return ink.atm(c, dk); };
    var b = { ox: x, oz: z0, U: [0, 1], W: [x < 0 ? -1 : 1, 0], z0: z0 };
    var h = 1.7, wall = A_(ink.plaster), cap = S.snow > 0.5 ? A_(ink.snow) : A_(ink.tile), key = A_(ink.dark);
    var kw = S.kw * clamp(7 / (z0 + 2), 0.55, 1.6);
    block(g, S, fq(S, b, 0, z1 - z0, 0, h, 0), wall, key, kw);
    block(g, S, fq(S, b, 0, z1 - z0, 0, 0.5, -0.01), mixc(wall, key, 0.45), key, kw);
    block(g, S, proj(S, b, [[-0.1, h - 0.05, -0.3], [z1 - z0 + 0.1, h - 0.05, -0.3], [z1 - z0 + 0.1, h + 0.25, 0.1], [-0.1, h + 0.25, 0.1]]), cap, key, kw);
    var e = face(S, b, [[0, 0, 0], [0, 0, 0.4], [0, h, 0.4], [0, h, 0]], [-1, 0, 0]); if (e) block(g, S, e, mixc(wall, key, 0.25), key, kw);
  }
  function wellAt(g, S, x, z) {
    var ink = S.ink, dk = depthK(S, z), A_ = function (c) { return ink.atm(c, dk); };
    var b = { ox: x - 0.5, oz: z, U: [1, 0], W: [0, 1], z0: z };
    var wood = A_(mixc(ink.wood, ink.paper, 0.15)), key = A_(ink.dark), kw = S.kw * clamp(7 / (z + 2), 0.55, 1.6), f;
    block(g, S, proj(S, b, [[0, 0, 0], [1, 0, 0], [1, 0.75, 0], [0, 0.75, 0]]), wood, key, kw);
    if ((f = face(S, b, [[1, 0, 0], [1, 0, 1], [1, 0.75, 1], [1, 0.75, 0]], [1, 0, 0]))) block(g, S, f, mixc(wood, key, 0.3), key, kw);
    if ((f = face(S, b, [[0, 0, 0], [0, 0, 1], [0, 0.75, 1], [0, 0.75, 0]], [-1, 0, 0]))) block(g, S, f, mixc(wood, key, 0.3), key, kw);
    block(g, S, proj(S, b, [[0, 0.75, 0], [1, 0.75, 0], [1, 0.75, 1], [0, 0.75, 1]]), S.snow > 0.5 ? A_(ink.snow) : mixc(key, ink.water, 0.3), key, kw);
    g.strokeStyle = css(key); g.lineWidth = kw * 1.6; g.beginPath(); seg3(g, S, b, [0.05, 0.75, 0.5], [0.05, 2.1, 0.5]); seg3(g, S, b, [0.95, 0.75, 0.5], [0.95, 2.1, 0.5]); seg3(g, S, b, [-0.1, 2.0, 0.5], [1.1, 2.0, 0.5]); g.stroke();
    g.lineWidth = kw * 0.6; g.beginPath(); seg3(g, S, b, [0.5, 2.0, 0.5], [0.5, 1.0, 0.5]); g.stroke();
    block(g, S, proj(S, b, [[-0.3, 2.0, -0.2], [1.3, 2.0, -0.2], [1.3, 2.35, 0.5], [-0.3, 2.35, 0.5]]), S.snow > 0.5 ? A_(ink.snow) : A_(ink.tile), key, kw);
    var bk = proj(S, b, [[0.4, 0.95, 0.5], [0.6, 1.2, 0.5]]); g.fillStyle = css(wood); g.fillRect(bk[0], bk[3], bk[2] - bk[0], bk[1] - bk[3]);
  }
  function towerAt(g, S, x, z) {
    var ink = S.ink, dk = depthK(S, z), A_ = function (c) { return ink.atm(c, dk); }, key = A_(ink.dark), kw = S.kw;
    var wall = A_(ink.plaster), roof = S.snow > 0.5 ? A_(ink.snow) : A_(ink.tile);
    var lv = 0;
    for (var i = 0; i < 3; i++) {
      var w = 6 - i * 1.4, h = i === 0 ? 6 : 3.4, b = { ox: x - w / 2, oz: z, U: [1, 0], W: [0, 1], z0: z };
      block(g, S, proj(S, b, [[0, lv, 0], [w, lv, 0], [w, lv + h, 0], [0, lv + h, 0]]), wall, key, kw);
      if (i === 1 && S.dark) block(g, S, proj(S, b, [[w * 0.35, lv + 1, -0.05], [w * 0.65, lv + 1, -0.05], [w * 0.65, lv + 2.2, -0.05], [w * 0.35, lv + 2.2, -0.05]]), mixc(ink.light, '#fff1c9', 0.35), key, kw);
      lv += h;
      block(g, S, proj(S, b, [[-1.4, lv - 0.2, -1.2], [w + 1.4, lv - 0.2, -1.2], [w * 0.7, lv + 1.2, w / 2], [w * 0.3, lv + 1.2, w / 2]]), roof, key, kw);
      lv += 0.6;
    }
  }
  function lanternString(g, S, z) {
    var ink = S.ink, hw = S.hw, k = pxlen(S, z), a = P3(S, -hw - 0.3, 2.7, z), b = P3(S, hw + 0.3, 2.7, z), sag = 0.7 * k;
    var lit = S.dark || S.p.time === 'dawn';
    var red = ink.land('#cf4a2f'), warm = mixc(ink.light, '#ffe6a6', 0.35);
    g.strokeStyle = css(ink.dark); g.lineWidth = S.kw * 0.7;
    g.beginPath(); g.moveTo(a[0], a[1]); g.quadraticCurveTo((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + sag * 2, b[0], b[1]); g.stroke();
    var n = Math.round(hw * 2 / 0.75);
    for (var i = 1; i < n; i++) {
      var u = i / n, x = lerp(a[0], b[0], u), y = lerp(a[1], b[1], u) + 4 * sag * u * (1 - u), r = 0.22 * k;
      if (lit) { g.fillStyle = css(ink.light, 0.13); g.beginPath(); g.arc(x, y + r * 1.3, r * 3.2, 0, TAU); g.fill(); }
      g.fillStyle = css(lit ? (i % 3 ? warm : mixc(red, warm, 0.45)) : (i % 3 ? red : ink.paper));
      g.beginPath(); g.ellipse(x, y + r * 1.3, r * 0.8, r, 0, 0, TAU); g.fill();
      g.strokeStyle = css(ink.dark); g.lineWidth = S.kw * 0.6; g.stroke();
      g.fillStyle = css(ink.dark); g.fillRect(x - r * 0.45, y + r * 0.2, r * 0.9, r * 0.18); g.fillRect(x - r * 0.45, y + r * 2.25, r * 0.9, r * 0.18);
    }
  }
  function banner(g, S, a, q) {
    var h = q.h * pxlen(S, q.z), ink = S.ink;
    g.strokeStyle = css(ink.dark); g.lineWidth = Math.max(S.kw, h * 0.025);
    g.beginPath(); g.moveTo(a[0] + h * 0.15, a[1] - h * 0.3); g.lineTo(a[0] + h * 0.15, a[1] - h * 2.0); g.stroke();
    g.fillStyle = css(mixc(ink.paper, ink.haze, S.dark ? 0.4 : 0.05)); g.fillRect(a[0] + h * 0.15, a[1] - h * 1.95, h * 0.3, h * 0.9);
    g.strokeStyle = css(ink.dark); g.lineWidth = S.kw * 0.6; g.strokeRect(a[0] + h * 0.15, a[1] - h * 1.95, h * 0.3, h * 0.9);
  }
  function peoplePlan(S, rr) {
    var p = S.p, ink = S.ink, out = [], hw = S.hw;
    var n = { hamlet: 2, village: 4, town: 7 }[p.kind];
    if (p.time === 'night') n = Math.ceil(n / 3);
    if (p.shortage) n = Math.max(1, Math.floor(n / 2));
    if (p.festival) n += 8;
    if (p.weather === 'storm') n = 1;
    var garments = [ink.land('#2f4060'), ink.land('#5b4535'), ink.land('#7a3b2c'), ink.land('#4c5a48'), ink.dark];
    for (var i = 0; i < n; i++) {
      var z = rr.range(4, Math.min(S.zEnd, 30)), x = rr.range(-hw, hw) * 0.8;
      var kinds = ['walk', 'walk', 'carry', 'broom', 'child', 'bundle', 'sit'];
      var kind = p.festival ? rr.pick(['walk', 'child', 'lantern', 'walk']) : rr.pick(kinds);
      if (kind === 'sit') x = (rr() < 0.5 ? -1 : 1) * (hw - 0.3);
      if (p.weather === 'rain' || p.weather === 'snow' || p.weather === 'storm') kind = rr() < 0.7 ? 'umbrella' : 'walk';
      if (p.time === 'night') kind = 'lantern';
      if (p.fire) kind = rr() < 0.6 ? 'bucket' : 'walk';
      out.push({ x: x, z: z, h: 1.55, col: ink.atm(rr.pick(garments), depthK(S, z)), kind: kind, seed: rr() * 1e9 | 0 });
    }
    if (p.mourning) {
      var wc = mixc(ink.paper, ink.haze, S.dark ? 0.4 : 0.06);
      for (var m = 0; m < 9; m++) out.push({ x: Math.sin(m * 1.7) * 0.5, z: 7 + m * 1.6, h: 1.55, col: ink.atm(wc, depthK(S, 7 + m * 1.6)), kind: 'mourner', seed: m * 977 + 5, banner: m % 4 === 0 });
    }
    return out;
  }

  // ------------------------------------------------------------------ threshold: one house front, close, at the hour of lamps
  function thresholdPlan(S) {
    var p = S.p, r = makeRng(S.seed, 'thresh'), A = S.A;
    var t = 'minka'; for (var i = 0; i < S.houses.length; i++) if (S.houses[i].type !== 'kura') { t = S.houses[i].type; break; }
    S.cam = { cx: r.range(-0.6, 0.6), ey: 1.5, F: 0.92, vpx: A * (0.5 + r.range(-0.07, 0.07)), yE: r.range(0.56, 0.62) };
    var L = r.range(9, 11.5), z = r.range(6.2, 7.2);
    S.home = { ox: -L / 2 + r.range(-1.2, 1.2), oz: z, U: [1, 0], W: [0, 1], L: L, D: 8, H: t === 'gable' ? 2.75 : 2.6, R: t === 'minka' ? 3.6 : 2.3, o: t === 'minka' ? 1.15 : 1.0, type: t, hip: t === 'minka', two: false, seedv: r() * 1e9 | 0, z0: z, z1: z, door: r.range(0.3, 0.6) };
    S.neighbour = { ox: (r() < 0.5 ? -1 : 1) * r.range(9, 12), oz: z + r.range(8, 14), U: [1, 0], W: [0, 1], L: 9, D: 7, H: 2.6, R: 3.2, o: 0.9, type: S.houses.length > 1 ? (S.houses[1].type === 'kura' ? 'kura' : 'minka') : 'minka', hip: true, seedv: r() * 1e9 | 0, z0: z + 10 };
    S.neighbour.hip = S.neighbour.type === 'minka';
    S.cornerSide = r() < 0.5 ? -1 : 1;
    S.lights = []; S.smokes = []; S.vy = S.cam.yE; S.yH = S.cam.yE;
  }
  function drawThreshold(g, S) {
    var ink = S.ink, p = S.p, A = S.A, h = S.home, rr = makeRng(S.seed, 'thdraw');
    drawSky(g, S);
    drawRanges(g, S);
    beyond(g, S);
    var snowy = S.snow > 0.5;
    g.fillStyle = css(snowy ? ink.snow : mixc(ink.near, ink.dark, 0.15)); g.fillRect(-0.1, S.cam.yE, A + 0.2, 1.2);
    drawBld(g, S, S.neighbour);
    tree3(g, S, -S.cornerSide * rr.range(7, 10), h.oz + rr.range(3, 6), rr.range(7, 10), S.terrain === 'forest' || S.terrain === 'mountain' ? 'cedar' : S.species);
    // the house: its own door is drawn by hand, the rest by the facade rules
    var doorU = h.L * h.door, dw = 1.9, lit = S.dark || p.time === 'dawn', c = colsFor(S, h);
    drawBld(g, S, h);
    var inner = lit ? c.lit : mixc(c.dark, c.wall, 0.12);
    block(g, S, fq(S, h, doorU, doorU + dw, 0, 1.9, -0.06), inner, c.key, c.kw);
    if (lit) { // the room inside: a hearth glow, a beam, a shelf
      g.fillStyle = css(mixc(c.lit, '#d9572c', 0.35)); poly(g, fq(S, h, doorU + 0.3, doorU + dw - 0.2, 0, 0.35, -0.07)); g.fill();
      g.fillStyle = css(mixc(c.lit, c.dark, 0.5)); poly(g, fq(S, h, doorU, doorU + dw, 1.55, 1.68, -0.07)); g.fill();
      poly(g, fq(S, h, doorU + 1.2, doorU + 1.9, 0.9, 1.0, -0.07)); g.fill();
    }
    // the door panel slid aside
    block(g, S, fq(S, h, doorU + dw - 0.05, doorU + dw + 0.85, 0, 1.9, -0.1), mixc(ink.wood, c.dark, 0.25), c.key, c.kw);
    g.strokeStyle = css(c.dark); g.lineWidth = c.kw * 0.6; g.beginPath();
    for (var ls = doorU + dw; ls < doorU + dw + 0.85; ls += 0.12) seg3(g, S, h, [ls, 0, -0.11], [ls, 1.9, -0.11]);
    g.stroke();
    // someone in the doorway, dark against the warm room
    var who = W3(h, doorU + dw * rr.range(0.35, 0.6), 0, 0.15), wp = P3(S, who[0], 0, who[2]);
    if (!p.shortage || rr() < 0.5) person(g, S, wp[0], wp[1], 1.52 * pxlen(S, who[2]), mixc(c.dark, ink.wood, 0.15), 'door', rr, 0);
    // doorstep stone and stepping stones to us
    var stone = snowy ? mixc(ink.snowShade, ink.dark, 0.15) : mixc(ink.plaster, ink.dark, 0.35);
    block(g, S, proj(S, h, [[doorU - 0.2, 0.02, -0.7], [doorU + dw + 0.2, 0.02, -0.7], [doorU + dw + 0.2, 0.02, -0.08], [doorU - 0.2, 0.02, -0.08]]), stone, c.key, c.kw);
    if (lit) { // warm light thrown out onto the ground: one flat block
      var reach = 4.5;
      g.fillStyle = css(ink.light, snowy ? 0.24 : 0.16);   // two printed steps: a faint long throw, a stronger pool at the sill
      poly(g, proj(S, h, [[doorU, 0.01, -0.06], [doorU + dw, 0.01, -0.06], [doorU + dw + 1.6, 0.01, -reach], [doorU - 1.2, 0.01, -reach]])); g.fill();
      poly(g, proj(S, h, [[doorU, 0.01, -0.06], [doorU + dw, 0.01, -0.06], [doorU + dw + 0.7, 0.01, -2.0], [doorU - 0.55, 0.01, -2.0]])); g.fill();
      // and the doorway figure's shadow in it
      g.fillStyle = css(mixc(c.dark, ink.light, 0.3), 0.55);
      var sx = doorU + dw * 0.5;
      poly(g, proj(S, h, [[sx - 0.18, 0.012, -0.1], [sx + 0.18, 0.012, -0.1], [sx + 0.5, 0.012, -2.6], [sx + 0.0, 0.012, -2.6]])); g.fill();
    }
    for (var s = 0; s < 4; s++) {
      var sw = W3(h, doorU + dw / 2 + rr.range(-0.5, 0.5), 0, -1.4 - s * 1.2), sp = P3(S, sw[0], 0, sw[2]), k = pxlen(S, sw[2]);
      g.fillStyle = css(stone); g.beginPath(); g.ellipse(sp[0], sp[1], 0.38 * k, 0.09 * k * (1 + 2 / sw[2]), 0, 0, TAU); g.fill();
      g.strokeStyle = css(c.key); g.lineWidth = c.kw * 0.8; g.stroke();
    }
    // a stone lantern or a rain barrel to one side, a planter to the other
    stoneLantern(g, S, W3(h, h.L * (h.door > 0.45 ? 0.12 : 0.88), 0, 0)[0], h.oz - 2.2);
    barrel(g, S, W3(h, h.L * (h.door > 0.45 ? 0.9 : 0.1), 0, 0)[0], h.oz - 0.7);
    if (snowy) { // icicles along the eave
      var eave = h.H - 0.12, oo = h.o;
      g.fillStyle = css(mixc(ink.snow, ink.skyMid, 0.2));
      for (var ic = -oo; ic < h.L + oo; ic += rr.range(0.25, 0.6)) { var a = proj(S, h, [[ic, eave, -oo], [ic + 0.06, eave, -oo], [ic + 0.03, eave - rr.range(0.15, 0.5), -oo]]); poly(g, a); g.fill(); }
    }
    // grass or snow mounds along the wall foot
    var gc = snowy ? ink.snow : mixc(ink.near, ink.tree2, 0.3);
    g.strokeStyle = css(mixc(gc, ink.dark, 0.35)); g.lineWidth = S.kw;
    if (!snowy) for (var gI = 0; gI < 60; gI++) { var gu = rr.range(-1, h.L + 1); if (gu > doorU - 0.4 && gu < doorU + dw + 0.4) continue; var ga = proj(S, h, [[gu, 0, -0.3 - rr() * 0.8]]), gh = rr.range(0.15, 0.4) * pxlen(S, h.oz - 0.6); g.beginPath(); g.moveTo(ga[0], ga[1]); g.lineTo(ga[0] + rr.range(-0.3, 0.3) * gh, ga[1] - gh); g.stroke(); }
    var ridge = P3(S, W3(h, h.L * 0.8, 0, h.D / 2)[0], h.H + h.R, h.oz + h.D / 2);
    if (!p.shortage) S.smokes.push({ x: ridge[0], y: ridge[1], s: 0.9 * pxlen(S, h.oz + h.D / 2), ph: 3 });
    if (p.fire) { var fp = P3(S, S.neighbour.ox + 4.5, S.neighbour.H + S.neighbour.R, S.neighbour.oz + 3); S.fireAt = { x: fp[0], y: fp[1], s: 1.5 * pxlen(S, S.neighbour.oz), base: fp[1] + 0.05 }; }
    if (p.festival) lanternString2(g, S, h);
    if (p.mourning) { var bb = W3(h, doorU - 0.6, 0, -0.3), bp = P3(S, bb[0], 0, bb[2]); banner(g, S, bp, { h: 1.6, z: bb[2] }); }
  }
  function lanternString2(g, S, h) {
    var ink = S.ink, a = proj(S, h, [[-h.o, h.H - 0.25, -h.o], [h.L + h.o, h.H - 0.25, -h.o]]);
    var k = pxlen(S, h.oz - h.o), n = 9, warm = mixc(ink.light, '#ffe6a6', 0.35), red = ink.land('#cf4a2f');
    for (var i = 0; i < n; i++) {
      var u = (i + 0.5) / n, x = lerp(a[0], a[2], u), y = lerp(a[1], a[3], u) + 0.25 * k, r = 0.2 * k;
      if (S.dark) { g.fillStyle = css(ink.light, 0.12); g.beginPath(); g.arc(x, y + r, r * 3.5, 0, TAU); g.fill(); }
      g.fillStyle = css(S.dark ? (i % 2 ? warm : mixc(red, warm, 0.4)) : red); g.beginPath(); g.ellipse(x, y + r, r * 0.8, r, 0, 0, TAU); g.fill();
      g.strokeStyle = css(ink.dark); g.lineWidth = S.kw * 0.7; g.stroke();
    }
  }

  function drawEyeFront(g, S) { cornerBranch(g, S); }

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
    S.kw = Math.max(0.0011, 1.05 / H);                    // key-block line width
    S.reg = [Math.max(0.0005, 0.7 / H), Math.max(0.0004, 0.5 / H)];   // registration offset of the colour blocks
    S.px = 1 / H;
    var back = layer(W, H), front = layer(W, H);
    var gb = back.getContext('2d'); gb.setTransform(H, 0, 0, H, 0, 0);
    var gf = front.getContext('2d'); gf.setTransform(H, 0, 0, H, 0, 0);
    if (p.shot === 'street') { streetPlan(S); drawStreet(gb, S); drawEyeFront(gf, S); }
    else if (p.shot === 'threshold') { thresholdPlan(S); drawThreshold(gb, S); drawEyeFront(gf, S); }
    else {
      drawBack(gb, S);
      S.roadAtBank = bez(S.roadP, 0.1)[0];
      drawFront(gf, S);
    }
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
