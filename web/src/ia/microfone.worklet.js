/* Roda no fio do som. Junta blocos de uns 100 ms e manda para a tela. */
class Microfone extends AudioWorkletProcessor {
  constructor() {
    super();
    this.b = new Float32Array(4096);
    this.n = 0;
  }
  process([entrada]) {
    const c = entrada[0];
    if (c) {
      for (const x of c) {
        this.b[this.n++] = x;
        if (this.n === this.b.length) {
          this.port.postMessage(this.b);
          this.b = new Float32Array(4096);
          this.n = 0;
        }
      }
    }
    return true;
  }
}
registerProcessor('microfone', Microfone);
