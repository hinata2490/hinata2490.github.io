// Minimal loader for kernel.wasm, shared by Node tools and tests.
// (The Observatory page carries the same few lines for the browser.)
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export async function loadKernel(path = fileURLToPath(new URL('../kernel.wasm', import.meta.url))) {
  const { instance } = await WebAssembly.instantiate(readFileSync(path), {});
  const ex = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const panicMessage = () => dec.decode(new Uint8Array(ex.memory.buffer, ex.uk_panic_ptr(), ex.uk_panic_len()));
  return {
    /** Send one JSON-able request, get the parsed JSON response. */
    call(request) {
      const bytes = enc.encode(JSON.stringify(request));
      const ptr = ex.uk_alloc(bytes.length);
      new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
      let len;
      try {
        len = ex.uk_call(ptr, bytes.length);
      } catch (e) {
        throw new Error(`kernel panic: ${panicMessage() || e.message}`);
      }
      ex.uk_free(ptr, bytes.length);
      return JSON.parse(dec.decode(new Uint8Array(ex.memory.buffer, ex.uk_out_ptr(), len)));
    },
  };
}
