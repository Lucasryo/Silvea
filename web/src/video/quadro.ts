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

/** Uma peça da tela, copiada a cada vez que se desenha. Fundo branco: transparente viraria preto do outro lado. */
export class Copia {
  readonly tela = document.createElement('canvas');
  #de: HTMLCanvasElement;
  #ouviu = false;
  #t: ReturnType<typeof setInterval>;
  #pinta = (): void => {
    const { width: w, height: h } = this.#de;
    if (w < 2 || h < 2) return;
    const q = Math.min(1, LARGO / w, ALTO / h), l = Math.round((w * q) / 2) * 2, a = Math.round((h * q) / 2) * 2;
    if (this.tela.width !== l || this.tela.height !== a) [this.tela.width, this.tela.height] = [l, a];
    const c = this.tela.getContext('2d')!;
    c.fillStyle = '#fff';
    c.fillRect(0, 0, l, a);
    c.drawImage(this.#de, 0, 0, l, a);
  };
  #desenhou = (): void => {
    this.#ouviu = true;
    this.#pinta();
  };
  constructor(de: HTMLCanvasElement) {
    this.#de = de;
    this.tela.getContext('2d');
    de.addEventListener('desenhou', this.#desenhou);
    // Parada, a peça não se desenha: acorda uma vez por segundo, para quem entrou depois ou perdeu um quadro.
    const acorda = (): void => {
      if (!this.#ouviu) this.#pinta();
      this.#ouviu = false;
      de.dispatchEvent(new Event('acorda'));
    };
    this.#t = setInterval(acorda, 1000);
    de.dispatchEvent(new Event('acorda'));
  }
  faixa(): MediaStreamTrack {
    return this.tela.captureStream(20).getVideoTracks()[0]!;
  }
  solta(): void {
    clearInterval(this.#t);
    this.#de.removeEventListener('desenhou', this.#desenhou);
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
