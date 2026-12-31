import { le, pede } from '../../nucleo/api';
import { untrack } from 'svelte';
import { passos } from '../../desfazer/passos.svelte';
import { avisos } from '../../nucleo/avisos.svelte';
import { copia, type Copia } from '../../nucleo/guarda';
import { uuid7 } from '../../nucleo/id';
import type { Avaliacao } from '../tipos';
import { sessao } from '../../nucleo/sessao.svelte';
import { aindaVencidos, ditos, escrito, naMargemAsContas, semBriga, semVencidos, valoresDitos, vence, type Dito, type Nota, type Vencidos } from './regra';
import type { Calculo, Resposta, ValorDaConta } from './tipos';

/** As contas da pessoa, uma vez só para a consulta inteira: a margem do texto, a parte Contas e o pop-out leem daqui. */
export class Contas {
  lista = $state.raw<Calculo[] | null>(null);
  /** O que foi digitado e ainda não vale, com o motivo. */
  fora = $state.raw<Record<string, string>>({});
  /** O que a pessoa trocou na tela. Nulo é "sem este número". */
  trocas = $state.raw<Record<string, ValorDaConta>>({});
  ditos = $state.raw<Record<string, ValorDaConta>>({});
  erro = $state.raw<unknown>(null);
  readonly paciente: string;
  #vez = 0;
  /** Um pedido está a caminho: o mesmo pedido não sai de novo. */
  #indo = false;
  #t: ReturnType<typeof setTimeout> | undefined;
  #pedido = '';
  /** O que a pessoa corrigiu e guardou: o texto continua com o antigo, e ele não volta por cima. Nem depois de recarregar a página. */
  #vencidos: Vencidos;
  #copia: Copia<Vencidos>;
  #texto: Record<string, ValorDaConta> = {};
  #solta: () => void;

  constructor(paciente: string) {
    this.paciente = paciente;
    this.#copia = copia<Vencidos>(`contas.${paciente}`, () => 0);
    this.#vencidos = this.#copia.le() ?? {};
    // Desfez ou refez algo na ficha: o número que a conta usou pode ser outro.
    this.#solta = $effect.root(() => {
      let vez = passos.vez;
      $effect(() => {
        if (passos.vez !== vez) untrack(() => {
          vez = passos.vez;
          if (!this.lista && !this.#indo) return;
          // A resposta que ainda vem saiu antes da mudança: não vale mais.
          this.#vez++;
          this.#logo(200);
        });
      });
    });
  }
  /** Responde a mais nova: a resposta que chega atrasada não volta o número. */
  async le(): Promise<void> {
    clearTimeout(this.#t);
    const vez = ++this.#vez, valores = { ...this.ditos, ...this.trocas }, c = `/pacientes/${this.paciente}/calculos`;
    this.#pedido = JSON.stringify(valores);
    this.#indo = true;
    try {
      const r = Object.keys(valores).length ? await pede<Resposta>('POST', c, { valores }) : await le<Resposta>(c);
      if (vez !== this.#vez) return;
      this.lista = r.contas;
      this.fora = r.fora;
      this.erro = null;
      const l = aindaVencidos(this.#vencidos, r.contas, this.trocas);
      if (l !== this.#vencidos) {
        this.#vence(l);
        this.#ouveTexto();
      }
    } catch (e) {
      if (vez === this.#vez) this.erro = e;
      throw e;
    } finally {
      if (vez === this.#vez) this.#indo = false;
    }
  }
  #vence(v: Vencidos): void {
    this.#vencidos = v;
    if (Object.keys(v).length) this.#copia.poe(v);
    else this.#copia.tira();
  }
  #logo(ms: number): void {
    clearTimeout(this.#t);
    this.#t = setTimeout(() => void this.le().catch(() => {}), ms);
  }
  troca(id: string, v: ValorDaConta): void {
    this.trocas = { ...this.trocas, [id]: v };
    this.#logo(140);
  }
  /** Volta ao que a ficha tem, mesmo que o texto diga outro. */
  volta(id: string): void {
    const { [id]: _, ...resto } = this.trocas;
    this.trocas = resto;
    this.#logo(0);
  }
  /** A parte Contas em duas palavras. */
  diz(): string {
    const c = this.lista?.filter((x) => x.resultado);
    return !c ? '' : c.length > 1 ? `${c.length} prontas` : c[0] ? escrito(c[0]) : 'Esperam um número';
  }
  leTexto(t: string): Dito[] {
    return ditos(t, sessao.hoje);
  }
  /** As contas entram ao lado das notas que o texto já tinha. */
  naMargem<T extends Nota>(antes: T[], l: Dito[], texto: string, fora: string[]): (T | Nota)[] {
    return semBriga<T | Nota>(antes, naMargemAsContas(l, this.lista ?? [], texto).filter((x) => !fora.includes(x.chave)));
  }
  /** O texto mudou. Espera a pessoa parar de digitar, e só pede quando algum número é outro. */
  doTexto(l: Dito[]): void {
    this.#texto = valoresDitos(l);
    this.#ouveTexto();
  }
  #ouveTexto(): void {
    const novos = semVencidos(this.#texto, this.#vencidos);
    if (JSON.stringify(novos) !== JSON.stringify(this.ditos)) this.ditos = novos;
    if (JSON.stringify({ ...novos, ...this.trocas }) !== this.#pedido || !(this.lista || this.#indo)) this.#logo(this.lista ? 500 : 0);
  }
  larga(): void {
    clearTimeout(this.#t);
    this.#vez++;
    this.#solta();
  }
  /** O digitado vira ficha de verdade, com volta pelo desfazer de sempre. */
  async guarda(fichas: Map<string, Record<string, number | string>>, atendimento: string | null, conferido = false): Promise<void> {
    for (const [ficha, valores] of fichas) {
      await pede<Avaliacao>('POST', `/pacientes/${this.paciente}/avaliacoes`, { id: uuid7(), ficha, valores, atendimento_id: atendimento, ...(conferido && { conferido }) }, { repete: true });
      this.#vence({ ...this.#vencidos, ...vence(this.#texto, valores) });
      this.ditos = semVencidos(this.ditos, this.#vencidos);
      this.trocas = Object.fromEntries(Object.entries(this.trocas).filter(([k]) => !(k in valores)));
    }
    avisos.mostra('Guardado na ficha');
    await this.le();
  }
}
