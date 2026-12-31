import { recado } from '../nucleo/api';
import { faixa, type Quadro } from './decodifica';
import { Quadros } from './quadros';
import { escura, fila, janelaDe, naoAbre, RETO, ritmo, type Janela, type Olho } from './regra';
import type { Estudo, Imagem } from './tipos';

/** Um exame aberto numa metade do palco: qual imagem, qual quadro, e como se olha para ela. */
export class Vista {
  readonly estudo: Estudo;
  readonly imagens: Imagem[];
  /** Qual imagem do exame. */
  i = $state(0);
  /** Qual quadro do filme. */
  q = $state(0);
  olho = $state.raw<Olho>(RETO);
  /** Nula enquanto vale a janela que o aparelho pediu. */
  minha = $state.raw<Janela | null>(null);
  inverte = $state(false);
  tocando = $state(false);
  erro = $state('');
  /** O quadro que está na placa. Troca a cada passo do filme. */
  atual = $state.raw<Quadro | null>(null);
  /** Anda quando chega quadro novo na memória, para a linha do filme se encher. */
  chegaram = $state(0);
  quadros = $state.raw<Quadros | null>(null);
  #faixa = $state.raw<[number, number] | null>(null);
  #volta = 0;
  #vez = 0;

  readonly imagem = $derived.by(() => this.imagens[this.i]);
  readonly dados = $derived.by(() => this.imagem?.dados ?? {});
  readonly motivo = $derived.by(() => (this.imagem ? naoAbre(this.imagem) : 'Este exame ainda não tem imagem.'));
  readonly n = $derived.by(() => (this.imagem?.formato === 'dicom' ? Math.max(1, this.imagem.quadros) : 1));
  readonly ehPapel = $derived.by(() => this.imagem?.formato === 'pdf' || Boolean(this.imagem?.dados.pdf));
  readonly ritmo = $derived.by(() => ritmo(this.dados));
  /** A janela que o aparelho pediu, ou a que a imagem tem. É para ela que se volta. */
  readonly dela = $derived.by<Janela>(() => (this.atual?.tipo === 'cor' ? { c: 127.5, l: 255 } : janelaDe(this.dados, this.#faixa)));
  readonly janela = $derived.by<Janela>(() => this.minha ?? this.dela);
  readonly avesso = $derived.by(() => (this.atual?.tipo !== 'cor' && escura(this.dados)) !== this.inverte);

  constructor(e: Estudo, imagem?: string, quadro = 0) {
    this.estudo = e;
    this.imagens = fila(e);
    const i = this.imagens.findIndex((x) => x.id === imagem);
    this.i = Math.max(0, i);
    this.#abre(i >= 0 ? quadro : 0);
  }
  #abre(q: number): void {
    this.para();
    this.quadros?.larga();
    this.quadros = null;
    this.atual = null;
    this.minha = null;
    this.inverte = false;
    this.erro = '';
    this.#faixa = null;
    this.q = Math.min(q, this.n - 1);
    if (!this.imagem || this.motivo || this.ehPapel) return;
    const x = new Quadros(this.imagem);
    x.aoChegar = () => void this.chegaram++;
    this.quadros = x;
    void this.vai(this.q);
  }
  /** Outra imagem do mesmo exame. O jeito de olhar fica, porque a pessoa já o acertou. */
  troca(i: number, q = 0): void {
    const n = Math.max(0, Math.min(this.imagens.length - 1, i));
    if (n === this.i) return void this.vai(q);
    this.i = n;
    this.#abre(q);
  }
  async vai(n: number): Promise<void> {
    const f = this.quadros;
    if (!f) return;
    this.q = Math.max(0, Math.min(this.n - 1, n));
    const vez = ++this.#vez;
    try {
      const q = f.ja(this.q) ?? (await f.quadro(this.q));
      if (vez !== this.#vez || f !== this.quadros) return;
      this.#faixa ??= faixa(q, this.dados);
      this.atual = q;
      this.erro = '';
    } catch (e) {
      if (vez !== this.#vez || f !== this.quadros) return;
      this.erro = e instanceof Error && ['rle', 'jpeg', 'curto', 'grande'].includes(e.message) ? 'Esta imagem chegou de um jeito que este visor não abre. Baixe o arquivo.' : recado(e);
      this.para();
    }
  }
  /** Um passo: dentro do filme, e no fim dele para a imagem vizinha. */
  passa(d: number): void {
    this.para();
    const q = this.q + d;
    if (q >= 0 && q < this.n) return void this.vai(q);
    const i = this.i + Math.sign(d);
    if (this.n === 1 && i >= 0 && i < this.imagens.length) this.troca(i);
  }
  /**
   * O filme anda pelo relógio, não pelo desenho: numa máquina lenta ele pula quadro, e a velocidade continua certa.
   * Quadro que ainda não chegou segura o filme, porque pular o que ninguém viu seria mentir.
   */
  toca(): void {
    if (this.n < 2 || !this.quadros || this.erro) return;
    this.tocando = true;
    let de = performance.now(), base = this.q;
    const anda = (t: number): void => {
      if (!this.tocando) return;
      const f = this.quadros!;
      const quer = Math.floor((t - de) / this.ritmo.ms);
      let foi = 0;
      while (foi < quer && f.ja((base + foi + 1) % this.n)) foi++;
      if (foi) {
        base = (base + foi) % this.n;
        de = foi === quer ? de + foi * this.ritmo.ms : t;
        void this.vai(base);
      } else if (quer) de = t - this.ritmo.ms;
      f.adianta(base, Math.min(this.n - 1, 60));
      this.#volta = requestAnimationFrame(anda);
    };
    this.quadros.adianta(this.q, 60);
    this.#volta = requestAnimationFrame(anda);
  }
  para(): void {
    this.tocando = false;
    cancelAnimationFrame(this.#volta);
  }
  /** O mesmo ajuste que se fez ao lado, na proporção da janela desta imagem. */
  segue(j: Janela, dela: Janela): void {
    const k = this.dela.l / (dela.l || 1);
    this.minha = { c: this.dela.c + (j.c - dela.c) * k, l: j.l * k };
  }
  inteira(): void {
    this.olho = RETO;
    this.minha = null;
    this.inverte = false;
  }
  larga(): void {
    this.para();
    this.quadros?.larga();
    this.quadros = null;
  }
}
