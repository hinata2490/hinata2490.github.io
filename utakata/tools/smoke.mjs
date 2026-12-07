// Smoke test of the built kernel.wasm: node tools/smoke.mjs
// Creates a world in WebAssembly, lives in it for a while through every
// command of the JSON API, and prints a little of what it sees.
import { loadKernel } from './kernel.mjs';

const k = await loadKernel();
const call = (req) => {
  const out = k.call(req);
  if (!out.ok) throw new Error(`${JSON.stringify(req)} failed: ${JSON.stringify(out)}`);
  return out;
};
const assert = (cond, msg) => {
  if (!cond) throw new Error('smoke: ' + msg);
};

const pong = call({ cmd: 'ping' });
assert(pong.kernel === 'utakata', 'ping');
assert(k.call({ cmd: 'no-such-command' }).ok === false, 'unknown command should fail');
assert(k.call({ cmd: 'summary' }).ok === false, 'summary without a world should fail');

let t = performance.now();
const sum = call({ cmd: 'new', seed: '20261207' });
const tNew = performance.now() - t;
assert(sum.population >= 2500 && sum.population <= 8000, `population ${sum.population}`);
assert(sum.settlements >= 12 && sum.settlements <= 15, `settlements ${sum.settlements}`);
console.log(`new: ${sum.date}、${sum.settlements}の集落に${sum.population}人 (${(tNew / 1000).toFixed(2)}s)`);

const map = call({ cmd: 'map' });
assert(map.settlements.length === sum.settlements && map.routes.length > 0 && map.realms.length === 3, 'map');
const here = sum.player.settlement;
const st = call({ cmd: 'settlement', id: here });
assert(st.population > 0 && st.trades.length > 0 && st.neighbours.length > 0, 'settlement');

const scene = call({ cmd: 'scene' });
assert(scene.people.length >= 4, 'scene people');
console.log(`scene: ${scene.date} ${scene.name} — ${scene.sky}`);
console.log(`       ${scene.feel}`);
for (const p of scene.people.slice(0, 3)) console.log(`       ${p.label}（${p.age}）: ${p.line}`);

const waited = call({ cmd: 'wait', days: 30 });
assert(waited.day === sum.day + 30, 'wait advances 30 days');
console.log(`wait 30 days: ${waited.news.length} things came to be known; e.g. ${waited.news.at(-1)?.text ?? '(nothing)'}`);

const cal = call({ cmd: 'calendar', days: 60 });
assert(Array.isArray(cal.entries), 'calendar');
if (cal.entries.length) console.log(`calendar: ${cal.entries[0].date}（${cal.entries[0].in_days}日後）${cal.entries[0].text}`);

const people = call({ cmd: 'people', settlement: here, limit: 5, sort: 'age' });
assert(people.rows.length === 5 && people.total === call({ cmd: 'settlement', id: here }).population, 'people');
const person = call({ cmd: 'person', id: people.rows[0].id });
assert(person.biography.length >= 1, 'biography');
console.log(`person: ${person.name}（${person.age}）${person.biography[0]}`);

const graves = call({ cmd: 'graveyard', limit: 3 });
assert(graves.total > 0 && graves.graves.length === 3, 'graveyard');
const dead = call({ cmd: 'person', id: graves.graves[0].id });
assert(dead.alive === false && dead.biography.length >= 1, 'the dead have biographies');
console.log(`grave: ${graves.graves[0].name}（${graves.graves[0].years}）${graves.graves[0].epitaph}`);

const found = call({ cmd: 'search', text: dead.given });
assert(found.rows.some((r) => r.id === dead.id), 'search finds the dead');

const to = st.neighbours[0];
const trip = call({ cmd: 'travel', to: to.id });
assert(trip.day === waited.day + to.days && trip.scene.settlement === to.id, 'travel');
console.log(`travel: ${trip.road[0]}`);
assert(k.call({ cmd: 'travel', to: to.id }).ok === false, 'travelling to where one already is should fail');

t = performance.now();
const step = call({ cmd: 'step', days: 3600 });
const tStep = performance.now() - t;
assert(step.events.length > 0 && step.events.every((e) => e.sig >= 2 && typeof e.text === 'string'), 'step events');
console.log(`step 10 years: ${step.events.length} notable events shown, ${step.omitted} omitted (${(tStep / 1000).toFixed(2)}s)`);
console.log(`       ${step.events.at(-1).date}、${step.events.at(-1).text}`);

const chron = call({ cmd: 'chronicle', settlement: to.id, min_sig: 2, limit: 5 });
assert(chron.events.length === 5, 'chronicle');

const h1 = call({ cmd: 'state_hash' }).hash;
assert(/^[0-9a-f]{16}$/.test(h1), 'state hash is 16 hex digits');
const saved = call({ cmd: 'save' });
call({ cmd: 'step', days: 400 });
const h2 = call({ cmd: 'state_hash' }).hash;
call({ cmd: 'load', data: saved.data });
assert(call({ cmd: 'state_hash' }).hash === h1, 'load restores the saved state');
call({ cmd: 'step', days: 400 });
assert(call({ cmd: 'state_hash' }).hash === h2, 'save -> load -> continue equals the uninterrupted run');

const m = call({ cmd: 'metrics' });
assert(m.metrics.births > 0 && typeof m.report === 'string', 'metrics');

console.log(`smoke ok: ${JSON.stringify(pong)}; save ${(saved.data.length / 1e6).toFixed(1)} MB; hash ${h2}`);
