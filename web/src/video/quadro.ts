/** Uma imagem que se mostra: aproxima, arrasta, e o outro lado vê igual. Sai como vídeo, a poucos quadros. */
const LARGO = 1280;
const ALTO = 960;
const LETRA = 5;

export class Quadro {
  readonly tela = document.createElement('canvas');
  #img: ImageBitmap;
  #z = 1;
  #x = 0.5;
  #y = 0.5;
  #t: ReturnType<typeof setInterval>;
  constructor(img: ImageBitmap) {
    this.#img = img;
    const q = Math.min(LARGO / img.width, ALTO / img.height, 1.5);
    this.tela.width = Math.max(2, Math.round((img.width * q) / 2) * 2);
    this.tela.height = Math.max(2, Math.round((img.height * q) / 2) * 2);
    this.#pinta();
    // Quem entrou depois também precisa de um quadro novo para ver.
    this.#t = setInterval(() => this.#pinta(), 1000 / LETRA);
  }
  get perto(): number {
    return this.#z;
  }
  faixa(): MediaStreamTrack {
    return this.tela.captureStream(LETRA).getVideoTracks()[0]!;
  }
  aproxima(vezes: number, x = 0.5, y = 0.5): void {
    const antes = this.#z;
    this.#z = Math.max(1, Math.min(8, this.#z * vezes));
    // O ponto debaixo do dedo fica no lugar.
    this.#x += (x - 0.5) * (1 / antes - 1 / this.#z);
    this.#y += (y - 0.5) * (1 / antes - 1 / this.#z);
    this.#prende();
  }
  arrasta(dx: number, dy: number): void {
    this.#x -= dx / this.#z;
    this.#y -= dy / this.#z;
    this.#prende();
  }
  #prende(): void {
    const m = 0.5 / this.#z;
    this.#x = Math.max(m, Math.min(1 - m, this.#x));
    this.#y = Math.max(m, Math.min(1 - m, this.#y));
    this.#pinta();
  }
  #pinta(): void {
    const c = this.tela.getContext('2d')!;
    const { width: w, height: h } = this.#img;
    const l = w / this.#z, a = h / this.#z;
    c.imageSmoothingQuality = 'high';
    c.drawImage(this.#img, this.#x * w - l / 2, this.#y * h - a / 2, l, a, 0, 0, this.tela.width, this.tela.height);
  }
  solta(): void {
    clearInterval(this.#t);
    this.#img.close();
  }
}

/** O ponto dentro do que o vídeo mostra de verdade, descontada a sobra dos lados. De 0 a 1, ou nada se caiu fora. */
export function dentro(px: number, py: number, caixa: { width: number; height: number }, w: number, h: number): { x: number; y: number } | null {
  if (!w || !h) return null;
  const q = Math.min(caixa.width / w, caixa.height / h);
  const x = (px - (caixa.width - w * q) / 2) / (w * q);
  const y = (py - (caixa.height - h * q) / 2) / (h * q);
  return x < 0 || y < 0 || x > 1 || y > 1 ? null : { x, y };
}
/** O caminho de volta: onde pôr a marca na caixa de quem vê. */
export function fora(x: number, y: number, caixa: { width: number; height: number }, w: number, h: number): { x: number; y: number } | null {
  if (!w || !h) return null;
  const q = Math.min(caixa.width / w, caixa.height / h);
  return { x: (caixa.width - w * q) / 2 + x * w * q, y: (caixa.height - h * q) / 2 + y * h * q };
}
