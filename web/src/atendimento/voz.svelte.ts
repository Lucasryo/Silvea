import { noAndroid } from '../nucleo/noapp';
import { FalaDoApp } from './falaDoApp';

/**
 * O microfone do ditado. Quem transforma a fala em texto é o navegador, não a Silvea: neste computador, quando ele
 * sabe fazer isso, ou no serviço de voz dele. No segundo caso a pessoa lê o aviso antes, uma vez por computador.
 */
interface Resultado { isFinal: boolean; 0: { transcript: string } }
interface Fala extends EventTarget {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  processLocally?: boolean;
  onresult: ((e: { resultIndex: number; results: ArrayLike<Resultado> }) => void) | null;
  onerror: ((e: { error: string }) => void) | null;
  onend: (() => void) | null;
  start(): void;
  stop(): void;
  abort(): void;
}
interface Opcoes { langs: string[]; processLocally: boolean }
interface FazFala { new (): Fala; available?: (o: Opcoes) => Promise<string>; install?: (o: Opcoes) => Promise<boolean> }

const w = globalThis as unknown as { SpeechRecognition?: FazFala; webkitSpeechRecognition?: FazFala };
const Fala: FazFala | undefined = noAndroid ? FalaDoApp : (w.SpeechRecognition ?? w.webkitSpeechRecognition);
export const temVoz = Boolean(Fala);

const CHAVE = 'silvea:ditado';
/** Microfone esquecido aberto numa sala de consulta não pode ficar ouvindo. */
const SILENCIO = 60_000;
const AQUI: Opcoes = { langs: ['pt-BR'], processLocally: true };
const DIZ: Record<string, string> = {
  'not-allowed': 'O microfone está bloqueado. Libere no cadeado ao lado do endereço.',
  'service-not-allowed': 'Este navegador não deixa ditar. Tente no Chrome ou no Edge.',
  'audio-capture': 'Não achei nenhum microfone.',
  network: 'O ditado precisa de internet, e ela caiu.',
};

class Voz {
  estado = $state<'parado' | 'abrindo' | 'avisa' | 'ouvindo'>('parado');
  /** O que está sendo dito agora e ainda pode mudar. */
  parcial = $state('');
  erro = $state('');
  #fala: Fala | null = null;
  #escreve: ((t: string) => void) | null = null;
  #calou: ReturnType<typeof setTimeout> | undefined;
  #curtas = 0;

  /** Sai do toque no botão: o navegador só baixa o idioma se a pessoa acabou de tocar. */
  async comeca(escreve: (t: string) => void): Promise<void> {
    if (!Fala || this.estado !== 'parado') return;
    this.erro = '';
    this.#escreve = escreve;
    this.estado = 'abrindo';
    const aqui = await this.#nesteComputador();
    if (this.#escreve !== escreve) return;
    if (aqui) return this.#abre(true);
    let sabe = false;
    try {
      sabe = localStorage.getItem(CHAVE) === 'sabe';
    } catch {
      /* navegador que não guarda: avisa de novo */
    }
    if (sabe) this.#abre(false);
    else this.estado = 'avisa';
  }
  aceita(): void {
    if (this.estado !== 'avisa') return;
    try {
      localStorage.setItem(CHAVE, 'sabe');
    } catch {
      /* vale só agora */
    }
    this.#abre(false);
  }
  async #nesteComputador(): Promise<boolean> {
    if (!Fala?.available || !Fala.install) return false;
    try {
      const s = await Fala.available(AQUI);
      if (s === 'available') return true;
      if (s === 'unavailable') return false;
      // Baixar pode demorar. Se não vier logo, vai pelo serviço, e da próxima vez já está aqui.
      return await Promise.race([Fala.install(AQUI), new Promise<false>((r) => setTimeout(() => r(false), 3000))]);
    } catch {
      return false;
    }
  }
  #abre(aqui: boolean): void {
    const f = new Fala!();
    f.lang = 'pt-BR';
    f.continuous = true;
    f.interimResults = true;
    if (aqui) f.processLocally = true;
    let desde = Date.now();
    f.onresult = (e) => {
      if (this.#fala !== f) return;
      this.#espera();
      let meio = '';
      for (let i = e.resultIndex; i < e.results.length; i++) {
        const r = e.results[i]!;
        if (r.isFinal) this.#escreve?.(r[0].transcript);
        else meio += r[0].transcript;
      }
      this.parcial = meio.trim();
    };
    f.onerror = (e) => {
      // Silêncio não é erro: o fim da escuta decide se abre de novo.
      if (this.#fala !== f || e.error === 'no-speech' || e.error === 'aborted') return;
      this.para();
      this.erro = DIZ[e.error] ?? 'O ditado parou. Toque para tentar de novo.';
    };
    f.onend = () => {
      if (this.#fala !== f) return;
      this.#curtas = Date.now() - desde < 800 ? this.#curtas + 1 : 0;
      if (this.#curtas > 3) {
        this.para();
        this.erro = 'O ditado parou. Toque para tentar de novo.';
        return;
      }
      desde = Date.now();
      try {
        f.start();
      } catch {
        this.para();
      }
    };
    this.#fala = f;
    this.#curtas = 0;
    try {
      f.start();
      this.estado = 'ouvindo';
      this.#espera();
    } catch {
      this.para();
      this.erro = 'O microfone não abriu. Tente de novo.';
    }
  }
  #espera(): void {
    clearTimeout(this.#calou);
    this.#calou = setTimeout(() => this.para(), SILENCIO);
  }
  /** O que estava no meio da frase entra como está: parar não joga fala fora. */
  para(): void {
    clearTimeout(this.#calou);
    const [f, resto, escreve] = [this.#fala, this.parcial, this.#escreve];
    this.#fala = null;
    this.#escreve = null;
    this.parcial = '';
    this.estado = 'parado';
    if (resto) escreve?.(resto);
    try {
      f?.abort();
    } catch {
      /* já tinha parado */
    }
  }
}
export const voz = new Voz();
