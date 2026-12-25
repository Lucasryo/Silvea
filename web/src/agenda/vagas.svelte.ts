import { le, pede, recado } from '../nucleo/api';
import type { Mudou } from '../nucleo/aovivo';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Compromisso, Id, Instante, Lista } from '../nucleo/tipos';
import type { Origem } from '../pecas/lugar';

export interface Chamado { id: Id; paciente: { id: Id; nome: string }; espera_id: Id | null; por: 'mensagem' | 'ligacao'; quem: string | null; chamado_em: Instante; responder_ate: Instante; resposta: 'quer' | 'recusou' | null; versao: number }
export interface Aberta {
  id: Id; profissional_id: Id; sala_id: Id | null; inicio: Instante; fim: Instante; criada_em: Instante; versao: number;
  de: { compromisso_id: Id; paciente_id: Id; nome: string; tipo_id: Id; desmarcou: boolean };
  dono: { id: Id; nome: string } | null;
  chamados: Chamado[];
}

/** As vagas que a clínica ainda não preencheu. São as mesmas para toda a equipe, e quem as guarda é o servidor. */
class Vagas {
  itens = $state.raw<Aberta[]>([]);
  /** A que acabou de abrir na mão desta pessoa. */
  nova = $state.raw<Id | null>(null);
  /** O pop-out das vagas, com uma já aberta ou todas. */
  pop = $state.raw<{ id: Id | null; de: Origem | undefined } | null>(null);
  #t: ReturnType<typeof setTimeout> | undefined;
  #solta: (() => void)[] = [];

  liga(): void {
    if (this.#solta.length || !sessao.pode('EditarAgenda')) return;
    this.#solta = [
      aoVivo.ouve('mudou', (d) => (d as Mudou).tipo === 'vaga' && this.#logo()),
      // Alguém entrou no lugar, ou saiu dele: a lista muda sem que a vaga em si mude.
      aoVivo.ouve('compromisso', () => (this.itens.length ? this.#logo() : undefined)),
      aoVivo.ouve('recarregue', () => this.#logo()),
    ];
    void this.busca();
  }
  desliga(): void {
    clearTimeout(this.#t);
    for (const f of this.#solta) f();
    this.#solta = [];
    this.itens = [];
    this.nova = this.pop = null;
  }
  #logo(): void {
    clearTimeout(this.#t);
    this.#t = setTimeout(() => void this.busca(), 250);
  }
  async busca(): Promise<void> {
    try {
      this.itens = (await le<Lista<Aberta>>('/agenda/abertas')).itens;
      if (this.nova && !this.uma(this.nova)) this.nova = null;
    } catch {
      /* a lista de vagas não pode derrubar a agenda */
    }
  }
  uma(id: Id | null): Aberta | undefined {
    return this.itens.find((v) => v.id === id);
  }
  /** Alguém saiu deste horário: mostra a vaga que nasceu dele, se nasceu. */
  async abriu(c: Compromisso): Promise<void> {
    if (!sessao.pode('EditarAgenda')) return;
    await this.busca();
    this.nova = this.itens.find((v) => v.de.compromisso_id === c.id && Date.parse(v.inicio) === Date.parse(c.inicio))?.id ?? null;
  }
  #poe(v: Aberta): void {
    this.itens = this.itens.map((x) => (x.id === v.id && x.versao <= v.versao ? v : x));
  }
  async #faz(f: () => Promise<Aberta>): Promise<boolean> {
    try {
      this.#poe(await f());
      return true;
    } catch (e) {
      avisos.ruim(recado(e));
      void this.busca();
      return false;
    }
  }
  cuida(v: Aberta, faz: 'pega' | 'solta'): Promise<boolean> {
    return this.#faz(() => pede<Aberta>('POST', `/agenda/abertas/${v.id}`, { versao: v.versao, faz }));
  }
  async fecha(v: Aberta, diz: string): Promise<void> {
    if (!(await this.#faz(() => pede<Aberta>('POST', `/agenda/abertas/${v.id}`, { versao: v.versao, faz: 'fecha' })))) return;
    this.itens = this.itens.filter((x) => x.id !== v.id);
    if (this.nova === v.id) this.nova = null;
    avisos.mostra(diz);
  }
  chama(v: Aberta, x: { paciente_id: Id; espera_id: Id | null; por: Chamado['por']; minutos: number }): Promise<boolean> {
    return this.#faz(() => pede<Aberta>('POST', `/agenda/abertas/${v.id}/chamados`, { id: uuid7(), ...x }, { repete: true }));
  }
  responde(c: Chamado, resposta: 'quer' | 'recusou'): Promise<boolean> {
    return this.#faz(() => pede<Aberta>('PATCH', `/agenda/chamados/${c.id}`, { versao: c.versao, resposta }));
  }
}
export const vagas = new Vagas();
