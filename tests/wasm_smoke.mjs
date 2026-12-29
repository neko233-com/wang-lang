// Smoke-test a `wang build --target wasm` bundle without a browser.
// Usage: node tests/wasm_smoke.mjs dist/wasm-hello
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { runInNewContext } from "node:vm";
import { runBundle } from "./wasm_harness.mjs";

// Exercise the generated page as well as the raw ABI. A working Wasm module
// alone does not guarantee that the browser can load it and run edited code.
async function checkPlayground(folder) {
  const html = readFileSync(join(folder, "index.html"), "utf8");
  const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)];
  assert.equal(scripts.length, 1, "expected the generated Playground script");
  const runtime = readFileSync(join(folder, "wang_wasm.wasm"));
  const bundle = JSON.parse(readFileSync(join(folder, "bundle.json"), "utf8"));
  const controls = {};
  for (const id of ["status", "editor", "highlight", "exit", "output", "run", "reset"]) {
    assert.ok(html.includes(`id="${id}"`), `missing control: ${id}`);
    controls[id] = {
      addEventListener(event, handler) { this[event] = handler; },
      appendChild(span) { this.textContent += span.textContent; },
      textContent: "",
    };
  }
  const page = {
    document: {
      getElementById: id => controls[id],
      createElement: () => ({}),
    },
    window: { addEventListener() {} },
    fetch: async url => {
      assert.equal(url, "wang_wasm.wasm");
      return new Response(runtime, { headers: { "Content-Type": "application/wasm" } });
    },
    TextEncoder, TextDecoder, WebAssembly, performance,
  };
  // load() is the last expression. Wait for the actual streaming compilation.
  await runInNewContext(scripts[0][1], page, { filename: "playground/index.html" });
  const { editor, status, run, output, reset } = controls;
  const source = bundle.files.find(file => file.name === bundle.entry).source;
  assert.equal(status.textContent, "ready", output.textContent);
  assert.equal(editor.value, source);
  run.click();
  assert.equal(status.textContent, "done", output.textContent);
  assert.match(controls.exit.textContent, /^exit 0 /);
  editor.value = 'fn main() { const value = 42; Io.Println(value); }';
  run.click();
  assert.equal(status.textContent, "done", output.textContent);
  assert.equal(output.textContent, "42\n");
  reset.click();
  assert.equal(editor.value, source);
  assert.equal(status.textContent, "ready");
}

const dir = process.argv[2] ?? "dist/wasm-hello";
const { code, output, errors, abi } = await runBundle(dir);

process.stdout.write(output);
process.stderr.write(errors);
if (code !== 0) {
  console.error(`wang wasm exited with ${code}`);
  process.exit(code);
}

await checkPlayground(dir);
console.error(`wang wasm ok (abi ${abi})`);
