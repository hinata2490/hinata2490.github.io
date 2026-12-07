// 世界カーネル（kernel.wasm）を別スレッドで動かす。
// 画面側とは { id, req } → { id, res | error } の往復だけで話す。
'use strict';

const ready = (async () => {
  const response = await fetch('kernel.wasm');
  if (!response.ok) throw new Error(`kernel.wasm を読み込めませんでした (${response.status})`);
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {});
  const ex = instance.exports;
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  const panicMessage = () =>
    dec.decode(new Uint8Array(ex.memory.buffer, ex.uk_panic_ptr(), ex.uk_panic_len()));
  return (request) => {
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
  };
})();

onmessage = async (e) => {
  const { id, req } = e.data;
  try {
    const kernel = await ready;
    postMessage({ id, res: kernel(req) });
  } catch (err) {
    postMessage({ id, error: String((err && err.message) || err) });
  }
};
