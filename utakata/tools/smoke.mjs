// Smoke test of the built kernel.wasm: node tools/smoke.mjs
import { loadKernel } from './kernel.mjs';

const k = await loadKernel();
const pong = k.call({ cmd: 'ping' });
if (!pong.ok) throw new Error('ping failed: ' + JSON.stringify(pong));
const bad = k.call({ cmd: 'no-such-command' });
if (bad.ok !== false) throw new Error('unknown command should fail');
console.log('smoke ok:', JSON.stringify(pong));
