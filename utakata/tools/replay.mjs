// Replay JSON requests (one per line, from stdin) in kernel.wasm; prints the
// same lines as `cargo run --release --example replay` does natively.
import { readFileSync } from 'node:fs';
import { loadKernel } from './kernel.mjs';

const k = await loadKernel();
for (const line of readFileSync(0, 'utf8').split('\n')) {
  if (!line.trim()) continue;
  const r = k.call(JSON.parse(line));
  console.log(`${r.ok} ${[...line].slice(0, 60).join('')}`);
}
console.log(`hash ${JSON.stringify(k.call({ cmd: 'state_hash' }).hash)}`);
