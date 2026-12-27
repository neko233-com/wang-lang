// Smoke-test the packaged wasm32 Embed boundary with a complete WANGWBC1
// archive built from fixtures/WebSdk.wang.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const [wasm, wbc] = process.argv.slice(2);
assert(wasm && wbc, "expected a wasm32 Embed runtime and the WBC SDK fixture");
const module = await WebAssembly.compile(await readFile(wasm));
const archive = await readFile(wbc);
const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });
const maxBytes = 16 * 1024 * 1024;
const valueSize = 40;
const configSize = 44;

function openInstance() {
  const { exports: api } = new WebAssembly.Instance(module, {});
  assert.equal(api.wang_embed_abi_version(), 2);
  assert.equal(api.wang_embed_web_scratch_version(), 1);
  assert.equal(api.wang_embed_enable_signed_updates, undefined);
  assert.equal(api.wang_embed_apply_signed_update, undefined);
  assert.equal(api.wang_embed_signed_update_epoch, undefined);
  return api;
}

function reserve(api, count) {
  const ptr = api.wang_embed_web_scratch_reserve(count);
  assert(ptr > 0 && ptr % 8 === 0);
  return ptr;
}

const one = openInstance();
const two = openInstance();
const region = reserve(one, maxBytes);
const independent = reserve(two, 16);
new Uint8Array(one.memory.buffer, region, maxBytes)[0] = 27;
new Uint8Array(one.memory.buffer, region, maxBytes)[maxBytes - 1] = 41;
new Uint8Array(two.memory.buffer, independent, 16)[0] = 97;
for (const bad of [0, -1, maxBytes + 1]) {
  assert.equal(one.wang_embed_web_scratch_reserve(bad), 0);
}
assert.equal(reserve(one, maxBytes), region);
assert.equal(new Uint8Array(one.memory.buffer, region, maxBytes)[0], 27);
assert.equal(new Uint8Array(one.memory.buffer, region, maxBytes)[maxBytes - 1], 41);
one.wang_embed_web_scratch_clear();
assert.equal(new Uint8Array(two.memory.buffer, independent, 16)[0], 97);
two.wang_embed_web_scratch_clear();

const init = reserve(one, configSize + 4);
new Uint8Array(one.memory.buffer, init, configSize + 4).fill(0);
new DataView(one.memory.buffer).setInt32(init + 32, 1, true);
assert.equal(one.wang_embed_init(init, init + configSize), 0);
const engine = new DataView(one.memory.buffer).getUint32(init + configSize, true);
assert(engine);

function call(name, value) {
  const fn = encoder.encode(name);
  const text = typeof value === "string" ? encoder.encode(value) : null;
  const base = reserve(one, valueSize * 2 + fn.length + (text?.length ?? 0));
  const output = base + valueSize;
  const namePtr = output + valueSize;
  const args = new DataView(one.memory.buffer);
  const bytes = new Uint8Array(one.memory.buffer);
  bytes.fill(0, base, namePtr);
  bytes.set(fn, namePtr);
  if (text) {
    const stringPtr = namePtr + fn.length;
    bytes.set(text, stringPtr);
    args.setInt32(base, 5, true);
    args.setUint32(base + 32, stringPtr, true);
    args.setUint32(base + 36, text.length, true);
  } else {
    args.setInt32(base, 2, true);
    args.setBigInt64(base + 8, value, true);
  }
  assert.equal(one.wang_embed_call(engine, 0, 0, namePtr, fn.length, base, 1, output), 0);
  const result = new DataView(one.memory.buffer);
  if (text) {
    assert.equal(result.getInt32(output, true), 5);
    const ptr = result.getUint32(output + 32, true);
    const len = result.getUint32(output + 36, true);
    return decoder.decode(new Uint8Array(one.memory.buffer, ptr, len));
  }
  assert.equal(result.getInt32(output, true), 2);
  return result.getBigInt64(output + 8, true);
}

try {
  const ptr = reserve(one, archive.length);
  new Uint8Array(one.memory.buffer, ptr, archive.length).set(archive);
  assert.equal(one.wang_embed_load_bytecode(engine, ptr, archive.length), 0);
  assert.equal(call("sample", 35n), 42n);
  assert.equal(call("mirror", "场景\0café"), "场景\0café");
  one.wang_embed_web_scratch_clear();
  assert.equal(call("sample", 35n), 42n);
} finally {
  one.wang_embed_shutdown(engine);
  one.wang_embed_web_scratch_clear();
}
console.log("Web Embed ABI 2: WBC calls, UTF-8, scratch bounds and instance isolation passed");
