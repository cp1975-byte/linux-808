// The audio thread: runs the plug-in's engine and reports where it is.
class L808 extends AudioWorkletProcessor {
  constructor(o) {
    super();
    const mod = new WebAssembly.Module(o.processorOptions.wasm);
    this.x = new WebAssembly.Instance(mod, {}).exports;
    this.x.l808_new(sampleRate);
    this.view();
    this.tick = 0;
    this.port.onmessage = ({ data }) => {
      const [name, ...args] = data;
      if (name.startsWith('put_')) {
        const [bytes, ...rest] = args;
        const at = this.x.l808_text(bytes.length); // may grow the memory, which replaces its buffer
        new Uint8Array(this.x.memory.buffer, at, bytes.length).set(bytes);
        this.x['l808_' + name](...rest);
      } else this.x['l808_' + name](...args);
    };
  }
  view() {
    const b = (this.buf = this.x.memory.buffer);
    this.l = new Float32Array(b, this.x.l808_left(), 128);
    this.r = new Float32Array(b, this.x.l808_right(), 128);
  }
  process(_, [out]) {
    const n = out[0].length;
    for (let at = 0; at < n; at += 128) {
      const k = Math.min(128, n - at);
      this.x.l808_render(k);
      if (this.buf !== this.x.memory.buffer) this.view(); // memory grew
      out[0].set(this.l.subarray(0, k), at);
      if (out[1]) out[1].set(this.r.subarray(0, k), at);
    }
    if (++this.tick % 8 === 0) this.port.postMessage(new Float32Array(this.x.memory.buffer, this.x.l808_state(), 37).slice());
    return true;
  }
}
registerProcessor('l808', L808);
