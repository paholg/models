// One thread of the pool: it has a wasm module of its own, and answers one
// call at a time.

let wasm;
let memory;

// The module logs a panic's message and then traps, and the trap's own error
// says nothing, so the message is kept to send in its place.
let panicked = '';
const log = console.error;
console.error = (...said) => {
  panicked = said.join(' ');
  log(...said);
};

// Every buffer in what a call returned: handed over rather than copied.
function buffers(value, found = new Set()) {
  if (ArrayBuffer.isView(value)) found.add(value.buffer);
  else if (value && typeof value === 'object') Object.values(value).forEach((v) => buffers(v, found));
  return found;
}

onmessage = async ({ data }) => {
  if (data.load) {
    const { glue, module, fonts } = data.load;
    wasm = await import(glue);
    ({ memory } = wasm.initSync({ module }));
    fonts.forEach((font) => wasm.add_font(font));
    postMessage({ ready: true });
    return;
  }
  const { call, args } = data;
  const start = performance.now();
  try {
    const value = wasm[call](...args);
    postMessage(
      { value, seconds: (performance.now() - start) / 1000, memory: memory.buffer.byteLength },
      [...buffers(value)],
    );
  } catch (error) {
    const broken = error instanceof WebAssembly.RuntimeError;
    postMessage({ error: broken ? panicked || error.message : error.message, broken });
  }
};
