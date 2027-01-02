import { recado } from '../nucleo/api';
import { uuid7 } from '../nucleo/id';
import { semAcento } from '../nucleo/texto';
import type { Dia, Id } from '../nucleo/tipos';
import type { Faz, Passo } from './entende';
import type { Mundo } from './mundo';
import type { Dito } from './quando';

export type Jeito = 'paciente' | 'escolha' | 'texto' | 'reais' | 'numero' | 'quando' | 'periodo' | 'dia' | 'remedio';
export interface Opcao { v: string; t: string; sub?: string; /** Só no remédio: a folha em que ele sai. */ tipo?: Remedio['tipo'] }
export interface Hora { dia: Dia; min: number; /** Por cima de quem já está marcado, porque a pessoa escolheu assim. */ encaixe?: true }
/** No fim do valor de uma opção de hora: a pessoa escolheu ficar nela mesmo ocupada. */
export const ENCAIXE = 'encaixe';
/** A opção de hora que a pessoa tocou, ou escreveu, de volta em dia e hora. */
export function deOpcao(v: string): Hora {
  const [dia, min, e] = v.split('T') as [string, string, string?];
  return { dia, min: Number(min), ...(e === ENCAIXE && { encaixe: true as const }) };
}
export interface Periodo { dia: Dia; ate: Dia; de: number; fim: number }
export interface Remedio { id: string | null; nome: string; unidade: string; /** Fora do catálogo não há: quem diz é a pessoa, na receita. */ tipo?: 'simples' | 'antibiotico' | 'controlado'; tipo_dito?: boolean; como: string }
export interface Campo {
  k: string;
  nome: string;
  jeito: Jeito;
  /** Nulo é o que ainda falta dizer. */
  v: unknown;
  /** Como se lê na gota. */
  t: string;
  /** De onde veio: "da sua frase", "da agenda de hoje". Nunca fica sem dizer. */
  de: string;
  /** O pedaço da frase que virou este campo. */
  trecho?: string | undefined;
  /** Dava para ler de outro jeito: a gota pede um olhar, e diz por quê. */
  confere?: string | undefined;
  /** Vale do jeito que está, mas foge do normal: o botão diz "mesmo assim". */
  mesmo?: boolean | undefined;
  precisa?: boolean;
  /** A pergunta, quando falta. */
  pede?: string | undefined;
  opcoes?: Opcao[] | undefined;
  /** O nome que não está no cadastro: quem pode, cria a ficha ali mesmo. */
  novo?: string | undefined;
}
/** O que cada pedido sabe fazer. `aqui` resolve sem sair da busca e só existe para o que se desfaz; `leva` abre a tela preenchida. */
export interface Regra {
  titulo: (c: Caso) => string;
  junta: (c: Caso) => Promise<void>;
  /** Outro campo mudou: o que dependia dele é visto de novo. */
  depois?: (c: Caso, k: string) => Promise<void>;
  aqui?: (c: Caso) => Promise<boolean>;
  leva?: (c: Caso) => Promise<void>;
  /** O que o botão diz, e o que continua sendo da pessoa. */
  botao: (c: Caso) => string;
  diz: (c: Caso) => string;
}

let conta = 0;
/** Um pedido na mesa: o que a frase disse, de onde veio o resto e o que ainda falta. */
export class Caso {
  readonly k = ++conta;
  readonly faz: Faz;
  campos = $state.raw<Campo[]>([]);
  vendo = $state(true);
  indo = $state(false);
  erro = $state('');
  /** Quando o servidor recusa e há outro jeito: "Marcar como encaixe". */
  saida = $state.raw<{ t: string; faz: () => Promise<boolean> } | null>(null);
  /** Impedimento que nenhum campo resolve. */
  nao = $state('');
  feito = $state(false);
  /** O horário que saiu daqui: é dele o comprovante, e é dele que se fala depois. */
  horario = $state<Id>('');
  /** A cobrança que saiu daqui: é dela o código do Pix. */
  conta = $state<Id>('');
  readonly #ids = new Map<string, Id>();
  /** O número do que vai ser gravado. O mesmo conteúdo leva o mesmo número: tentar de novo depois de uma queda não grava dois. */
  id(...dito: unknown[]): Id {
    const k = JSON.stringify(dito);
    const x = this.#ids.get(k) ?? uuid7();
    this.#ids.set(k, x);
    return x;
  }
  constructor(readonly p: Passo, readonly m: Mundo, readonly r: Regra) {
    this.faz = p.faz;
  }
  /** O primeiro que a pessoa precisa dizer. */
  readonly falta = $derived(this.campos.find((c) => c.precisa && c.v === null));
  readonly pronto = $derived(!this.vendo && !this.falta && !this.nao);

  async olha(): Promise<this> {
    try {
      await this.r.junta(this);
    } catch (e) {
      this.nao = recado(e);
    }
    this.vendo = false;
    return this;
  }
  acha(k: string): Campo | undefined {
    return this.campos.find((c) => c.k === k);
  }
  /** O valor de um campo. Quem pergunta sabe o tipo, porque é a mesma regra que o pôs. */
  v<T>(k: string): T | null {
    return (this.acha(k)?.v ?? null) as T | null;
  }
  poe(c: Campo): void {
    this.campos = this.acha(c.k) ? this.campos.map((x) => (x.k === c.k ? c : x)) : [...this.campos, c];
  }
  tira(k: string): void {
    this.campos = this.campos.filter((c) => c.k !== k);
  }
  /** A pessoa mexeu: agora a origem é ela, e a dúvida acabou. */
  async muda(k: string, v: unknown, t: string): Promise<void> {
    const c = this.acha(k);
    if (!c) return;
    this.erro = '';
    this.saida = null;
    this.poe({ ...c, v, t, de: 'você disse agora', trecho: c.trecho && semAcento(t).includes(semAcento(c.trecho)) ? c.trecho : undefined, confere: undefined, mesmo: undefined });
    if (this.r.depois) {
      this.vendo = true;
      await this.r.depois(this, k).catch((e: unknown) => (this.erro = recado(e)));
      this.vendo = false;
    }
  }
}
/** O campo que a frase respondeu. */
export const daFrase = <T>(d: Dito<T>): Pick<Campo, 'v' | 'de' | 'trecho' | 'confere'> => ({ v: d.v, de: 'da sua frase', trecho: d.trecho, confere: d.palpite ? 'Entendi assim. Confira.' : undefined });
/** De onde a troca à mão parte: do que está no campo, ou do dia e da hora ditos, mesmo que aquela hora não esteja livre. Trocar só a hora não traz o dia de volta para hoje. */
export const partida = (p: Pick<Passo, 'dia' | 'hora' | 'turno'>, v: Hora | null, hoje: Dia): Hora => v ?? { dia: p.dia?.v ?? hoje, min: p.hora?.v ?? (p.turno?.v.de || 540) };
