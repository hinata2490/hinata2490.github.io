// WASM half of the native == WASM check, and the WASM timings:
//   node tools/determinism.mjs [seed] [years] [checkpoints]
// Prints the same lines as `cargo run --release --example hash` (stdout);
// timings go to stderr. tools/check.sh compares the two outputs.
import { loadKernel } from './kernel.mjs';

const seed = process.argv[2] ?? '1';
const years = Number(process.argv[3] ?? 100);
const checkpoints = Math.max(1, Number(process.argv[4] ?? 4));

const k = await loadKernel();
const call = (req) => {
  const out = k.call(req);
  if (!out.ok) throw new Error(`${JSON.stringify(req)} -> ${JSON.stringify(out)}`);
  return out;
};
const line = (year) => {
  const sum = call({ cmd: 'summary' });
  const { hash } = call({ cmd: 'state_hash' });
  console.log(`seed=${seed} year=${year} day=${sum.day} population=${sum.population} events=${sum.events} hash=${hash}`);
};
const ms = (t) => `${((performance.now() - t) / 1000).toFixed(2)}s`;

let t = performance.now();
call({ cmd: 'new', seed: String(seed) });
console.error(`wasm: new (150-year pre-roll) ${ms(t)}`);
line(0);
t = performance.now();
let done = 0;
for (let c = 1; c <= checkpoints; c++) {
  const target = Math.floor((years * c) / checkpoints);
  call({ cmd: 'step', days: (target - done) * 360 });
  done = target;
  line(target);
}
console.error(`wasm: ${years}-year skip ${ms(t)}`);
t = performance.now();
const { hash } = call({ cmd: 'state_hash' });
console.error(`wasm: state_hash ${ms(t)} (${hash})`);
t = performance.now();
const saved = call({ cmd: 'save' });
console.error(`wasm: save ${ms(t)} (${saved.data.length} chars)`);
