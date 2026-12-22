import type { Marca } from '../nucleo/tipos';
import { EQUIPE, HORARIOS, type Horario } from './regra';

export interface Feito { n: number; min: number; texto: string; alvo: string; vai: () => void; volta: () => void; desfeito: boolean }
export interface Receita { nome: string; como: string; assinada: boolean }

/** O dia que o visitante mexe. O que ele faz de manhã continua valendo no fechamento, como no sistema. */
class DiaDaVitrine {
  minuto = $state(460);
  horarios = $state.raw<Horario[]>(HORARIOS);
  texto = $state('');
  marcas = $state.raw<Marca[]>([]);
  receita = $state.raw<Receita | null>(null);
  retorno = $state(false);
  pago = $state<'pix' | 'credito' | 'debito' | 'dinheiro' | null>(null);
  confirmados = $state.raw<string[]>([]);
  conferido = $state(0);
  fechado = $state(false);
  feitos = $state<Feito[]>([]);
  aviso = $state.raw<{ n: number; texto: string; de: number | null } | null>(null);
  #n = 0;
  #relogio = 0;

  readonly nair = $derived(this.horarios.find((x) => x.id === 'nair')!);
  readonly medico = $derived(EQUIPE.find((x) => x.id === this.nair.prof)!);
  readonly vivos = $derived(this.feitos.filter((f) => !f.desfeito));

  /** Tudo que se faz passa por aqui: por isso tudo volta. */
  faz(alvo: string, texto: string, vai: () => void, volta: () => void): void {
    vai();
    const f = { n: ++this.#n, min: Math.floor(this.minuto), texto, alvo, vai, volta, desfeito: false };
    this.feitos.push(f);
    this.#mostra(texto, f.n);
  }
  desfaz(n: number): void {
    const i = this.feitos.findIndex((x) => x.n === n);
    const f = this.feitos[i];
    if (!f || f.desfeito) return;
    f.volta();
    // O que veio depois sobre a mesma coisa se apoiava neste passo: volta junto.
    for (const x of this.feitos.slice(i)) if (x.alvo === f.alvo) x.desfeito = true;
    this.#mostra(`Desfeito: ${f.texto}`, null);
  }
  refaz(n: number): void {
    const f = this.feitos.find((x) => x.n === n);
    if (!f?.desfeito) return;
    f.vai();
    f.desfeito = false;
    this.#mostra(f.texto, n);
  }
  #mostra(texto: string, de: number | null): void {
    this.aviso = { n: ++this.#n, texto, de };
    this.segue();
  }
  segura(): void {
    clearTimeout(this.#relogio);
  }
  segue(): void {
    this.segura();
    this.#relogio = window.setTimeout(() => (this.aviso = null), 6000);
  }
  calmo(): boolean {
    return matchMedia('(prefers-reduced-motion: reduce)').matches;
  }
}
export const dia = new DiaDaVitrine();
