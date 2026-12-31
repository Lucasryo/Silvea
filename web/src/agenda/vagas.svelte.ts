import { garantia } from '../dinheiro/fonte.svelte';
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

const ocupa = (c: Compromisso): boolean => c.situacao !== 'cancelado' && c.situacao !== 'faltou';
/** O pedaço da agenda que o horário toma. Quem desmarcou ou faltou não toma nenhum. */
const lugar = (c: Compromisso): string => (ocupa(c) ? `${c.profissional_id} ${c.inicio} ${c.fim}` : '');
const entrou = (c: Compromisso, v: Aberta): boolean => ocupa(c) && c.profissional_id === v.profissional_id && Date.parse(c.inicio) < Date.parse(v.fim) && Date.parse(c.fim) > Date.parse(v.inicio);

/** As vagas que a clínica ainda não preencheu. São as mesmas para toda a equipe, e quem as guarda é o servidor. */
class Vagas {
  itens = $state.raw<Aberta[]>([]);
  /** A que acabou de abrir na mão desta pessoa. */
  nova = $state.raw<Id | null>(null);
  /** O pop-out das vagas, com uma já aberta ou todas. */
  pop = $state.raw<{ id: Id | null; de: Origem | undefined } | null>(null);
  #t: ReturnType<typeof setTimeout> | undefined;
  #tarde: ReturnType<typeof setTimeout> | undefined;
  #solta: (() => void)[] = [];
  #vez = 0;
  /** A última leitura chegou inteira e nenhuma está a caminho: só assim dá para dizer que um aviso não muda a lista. */
  #certa = false;
  /** De quem é a vaga que está para aparecer como nova. */
  #saiu: Compromisso | null = null;

  liga(): void {
    if (this.#solta.length || !sessao.pode('EditarAgenda')) return;
    this.#solta = [
      aoVivo.ouve('mudou', (d) => (d as Mudou).tipo === 'vaga' && this.#logo()),
      aoVivo.ouve('recarregue', () => this.#logo()),
    ];
    void this.busca();
  }
  desliga(): void {
    this.#paraDeEsperar();
    for (const f of this.#solta) f();
    this.#solta = [];
    this.itens = [];
    this.nova = this.pop = this.#saiu = null;
    this.#vez++;
  }
  #paraDeEsperar(): void {
    clearTimeout(this.#t);
    clearTimeout(this.#tarde);
    this.#tarde = undefined;
  }
  /** Junta avisos seguidos e sorteia a espera: a equipe toda ouve junto. */
  #logo(): void {
    clearTimeout(this.#t);
    this.#t = setTimeout(() => void this.busca(), 200 + Math.random() * 500);
  }
  /**
   * Um horário mudou, aqui ou em outro aparelho: alguém entrou numa vaga, ou saiu de uma, sem que a vaga em si mude.
   * Confirmar, chegar e atender não mudam o lugar de ninguém, e são quase todos os avisos do dia: esses não releem nada.
   * `antes` é o horário como o servidor o contou da última vez, e falta quando a tela não sabe. Se ele pulou um aviso, o
   * lugar guardado é velho: igual ao de agora não quer dizer que ninguém saiu do lugar.
   */
  mexeu(antes: Compromisso | undefined, c: Compromisso): void {
    if (!this.#solta.length) return;
    // A vaga cuja hora passou sai da lista na leitura seguinte.
    if (this.#certa && this.itens.every((v) => Date.parse(v.inicio) > sessao.agora)) {
      const parado = antes ? antes.versao + 1 === c.versao && lugar(antes) === lugar(c) : c.versao === 1 && !this.itens.some((v) => entrou(c, v));
      if (parado && !this.itens.length) return;
      // Sem vaga na lista e sem saber de onde a pessoa saiu, quase nunca há o que mostrar: basta a leitura de garantia.
      if (parado || !(antes || this.itens.length)) {
        this.#tarde ??= setTimeout(() => void this.busca(), garantia());
        return;
      }
    }
    this.#logo();
  }
  async busca(): Promise<void> {
    this.#paraDeEsperar();
    const vez = ++this.#vez;
    this.#certa = false;
    try {
      const { itens } = await le<Lista<Aberta>>('/agenda/abertas');
      if (vez !== this.#vez) return;
      this.itens = itens;
      this.#certa = true;
      const c = this.#saiu;
      this.#saiu = null;
      if (c) this.nova = itens.find((v) => v.de.compromisso_id === c.id && Date.parse(v.inicio) === Date.parse(c.inicio))?.id ?? null;
      else if (this.nova && !this.uma(this.nova)) this.nova = null;
    } catch {
      /* a lista de vagas não pode derrubar a agenda */
    }
  }
  uma(id: Id | null): Aberta | undefined {
    return this.itens.find((v) => v.id === id);
  }
  /** Alguém saiu deste horário: mostra a vaga que nasceu dele, se nasceu. Quem soube pelo aviso espera a sua vez. */
  abriu(c: Compromisso, peloAviso: boolean): void {
    if (!sessao.pode('EditarAgenda')) return;
    this.#saiu = c;
    if (!peloAviso) return void this.busca();
    // A leitura que já estava a caminho pode ter saído antes da vaga nascer.
    this.#vez++;
    this.#certa = false;
    this.#logo();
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
