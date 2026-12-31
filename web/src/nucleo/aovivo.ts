/** Fio ao vivo com o servidor. Cai, espera um tempo sorteado e volta; aba esquecida fecha e reabre ao voltar. */
import { espera } from './espera';

export type TipoVivo = 'compromisso' | 'espera' | 'atendimento' | 'modulos' | 'comunicado' | 'ajuda' | 'mudou' | 'recarregue';
const TIPOS: TipoVivo[] = ['compromisso', 'espera', 'atendimento', 'modulos', 'comunicado', 'ajuda', 'mudou'];
type Ouvinte = (dado: unknown) => void;

/** `mudou` só diz o que mudou: a tela que mostra aquilo busca de novo. */
export interface Mudou { tipo: string; id: string; versao: number }

export interface Fio {
  onopen: ((e: Event) => void) | null;
  onerror: ((e: Event) => void) | null;
  addEventListener(tipo: string, f: (e: MessageEvent<string>) => void): void;
  close(): void;
}
export interface Meio {
  abre: () => Fio;
  /** Confere a sessão quando o fio não abre: `EventSource` não conta o motivo. */
  confere: () => Promise<void>;
  /** A mudança pode ser desta tela, e então ela não espera: quem desfez algo olha para o lugar dele. */
  minha?: () => boolean;
  sorte?: () => number;
  estado?: (ligado: boolean) => void;
}

/** O servidor dá sinal a cada 20 segundos. Sem nenhum por este tempo, o fio parou sem avisar: rede que mudou, computador que dormiu. */
export const MUDO = 65_000;
/** Aba escondida por mais que isto solta a conexão. */
export const ESQUECIDA = 5 * 60_000;
/** O banco volta e o servidor manda todas as telas buscarem de novo no mesmo instante: cada uma sorteia a sua hora dentro deste tempo. */
export const ESPALHA = 5_000;

export class AoVivo {
  #meio: Meio;
  #fio: Fio | null = null;
  #ouvintes = new Map<TipoVivo, Set<Ouvinte>>();
  #volta: ReturnType<typeof setTimeout> | undefined;
  #esquece: ReturnType<typeof setTimeout> | undefined;
  #mudo: ReturnType<typeof setTimeout> | undefined;
  #busca: ReturnType<typeof setTimeout> | undefined;
  #tentativa = 0;
  #caiu = false;
  #querido = false;

  constructor(meio: Meio) {
    this.#meio = meio;
  }
  ouve(tipo: TipoVivo, f: Ouvinte): () => void {
    let s = this.#ouvintes.get(tipo);
    if (!s) this.#ouvintes.set(tipo, (s = new Set()));
    s.add(f);
    return () => s.delete(f);
  }
  #conta(tipo: TipoVivo, dado: unknown): void {
    for (const f of this.#ouvintes.get(tipo) ?? []) f(dado);
  }
  #recarrega(): void {
    clearTimeout(this.#busca);
    this.#busca = undefined;
    this.#conta('recarregue', {});
  }
  liga(): void {
    this.#querido = true;
    if (!this.#fio && !this.#volta) this.#abre();
  }
  desliga(): void {
    this.#querido = false;
    this.#caiu = false;
    this.#solta();
  }
  #solta(): void {
    clearTimeout(this.#volta);
    clearTimeout(this.#esquece);
    clearTimeout(this.#mudo);
    clearTimeout(this.#busca);
    this.#volta = this.#esquece = this.#busca = undefined;
    this.#fio?.close();
    this.#fio = null;
  }
  #abre(): void {
    this.#volta = undefined;
    const fio = (this.#fio = this.#meio.abre());
    fio.onopen = () => {
      this.#tentativa = 0;
      this.#meio.estado?.(true);
      // Enquanto esteve fora, avisos se perderam: busca de novo.
      if (this.#caiu) this.#recarrega();
      this.#caiu = false;
    };
    fio.onerror = () => {
      if (this.#fio !== fio) return;
      clearTimeout(this.#mudo);
      fio.close();
      this.#fio = null;
      this.#caiu = true;
      this.#meio.estado?.(false);
      // A segunda falha seguida pode ser sessão encerrada de longe: quem saiu não fica olhando a tela da clínica.
      if (this.#tentativa === 1) void this.#meio.confere().catch(() => {});
      this.#volta = setTimeout(() => this.#abre(), espera(this.#tentativa++, 1500, 60_000, this.#meio.sorte));
    };
    // Só vigia depois do primeiro sinal com nome: servidor de antes não manda, e parado ali é o normal.
    fio.addEventListener('vivo', () => {
      clearTimeout(this.#mudo);
      this.#mudo = setTimeout(() => fio.onerror?.(new Event('error')), MUDO);
    });
    // Pedido repetido durante a espera é a mesma busca, que ainda vai sair.
    fio.addEventListener('recarregue', () => {
      if (this.#meio.minha?.()) return this.#recarrega();
      this.#busca ??= setTimeout(() => this.#recarrega(), (this.#meio.sorte ?? Math.random)() * ESPALHA);
    });
    for (const t of TIPOS) {
      fio.addEventListener(t, (e) => {
        let dado: unknown = {};
        try {
          dado = JSON.parse(e.data);
        } catch {
          /* aviso sem corpo */
        }
        this.#conta(t, dado);
      });
    }
  }
  /** A internet voltou: não espera a vez. */
  acorda(): void {
    if (!this.#volta || !this.#querido) return;
    clearTimeout(this.#volta);
    this.#volta = setTimeout(() => this.#abre(), (this.#meio.sorte ?? Math.random)() * 1000);
  }
  /** Chamar quando a aba aparece ou some. */
  visivel(sim: boolean): void {
    clearTimeout(this.#esquece);
    if (!this.#querido) return;
    if (!sim) {
      this.#esquece = setTimeout(() => {
        this.#solta();
        this.#caiu = true;
      }, ESQUECIDA);
    } else if (!this.#fio && !this.#volta) {
      // Todo mundo volta do almoço junto: sorteia até um segundo.
      this.#volta = setTimeout(() => this.#abre(), (this.#meio.sorte ?? Math.random)() * 1000);
    }
  }
}
