import { ehErro, ErroApi, le, pede } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { Fila, type EstadoFila } from '../nucleo/fila';
import { copia, igual, type Copia } from '../nucleo/guarda';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import { lista } from '../nucleo/texto';
import type { ArcadaApi, Id, Lista, PassoArcada, Procedimento, TipoCaminho } from '../nucleo/tipos';
import { caminhos, doPlano, enxuga, novoPasso, precisa, TODOS, TRAT, visitas, type Dente, type Dentes } from './dados';

interface Folha { dentes: Dentes; plano: PassoArcada[] }

/** A boca de uma pessoa aberta na tela. Salva sozinha e desfaz o último passo. */
export class Arcada {
  dentes = $state.raw<Dentes>({});
  plano = $state.raw<PassoArcada[]>([]);
  tabela = $state.raw<Procedimento[] | null>(null);
  orcamento = $state.raw<ArcadaApi['orcamento']>(null);
  estado = $state<EstadoFila>('salvo');
  recusa = $state('');
  /** O que está no servidor quando os dois mudaram. */
  outro = $state.raw<ArcadaApi | null>(null);
  readonly paciente: Id;
  readonly podeMarcar = sessao.pode('EditarProntuario');
  readonly podeOrcar = sessao.pode('Prescrever') && Boolean(sessao.eu?.usuario.profissional_id);
  readonly vePreco = sessao.pode('VerFinanceiro') || sessao.pode('VenderPacote') || sessao.pode('LancarAtendimento');
  pedem = $derived(TODOS.filter((n) => precisa(n, this.dentes[n])));
  semCaminho = $derived(this.pedem.filter((n) => !this.plano.some((p) => p.n === n)));
  visitas = $derived(visitas(this.plano, this.tabela));
  total = $derived(this.visitas.reduce((s, v) => s + v.val, 0));
  semPreco = $derived(this.visitas.reduce((s, v) => s + v.semPreco, 0));
  #fila: Fila<Folha>;
  #copia: Copia<Folha>;

  constructor(paciente: Id, a: ArcadaApi) {
    this.paciente = paciente;
    this.#copia = copia(`arcada.${paciente}`, () => this.#fila.versao);
    this.#fila = new Fila<Folha>(a.versao, {
      manda: async (f, versao) => {
        const r = await this.#sobe(f, versao);
        this.orcamento = r.orcamento;
        this.#copia.remarca(r.versao);
        return r;
      },
      entende: (e) => (ehErro(e, 'versao_antiga') ? 'conflito' : e instanceof ErroApi && (e.status === 0 || e.status >= 500) ? 'repete' : 'recusado'),
      muda: (e, erro) => {
        this.estado = e;
        this.recusa = e === 'recusado' && erro instanceof ErroApi ? erro.message : '';
        if (e === 'conflito') void this.#confere();
      },
      guarda: this.#copia,
    });
    this.#recebe(a);
    const g = this.podeMarcar ? this.#copia.antiga() : null;
    if (g && !igual(g.v, { dentes: a.dentes, plano: a.plano })) {
      this.dentes = g.v.dentes;
      this.plano = g.v.plano;
      if (g.versao === a.versao) this.#fila.poe(this.#agora());
      else {
        this.estado = 'conflito';
        this.outro = a;
      }
    } else this.#copia.tira();
    if (this.vePreco) void le<Lista<Procedimento>>('/procedimentos').then((l) => (this.tabela = l.itens), () => {});
  }
  #recebe(a: ArcadaApi): void {
    this.dentes = a.dentes;
    this.plano = a.plano;
    this.orcamento = a.orcamento;
  }
  #sobe(f: Folha, versao: number, segura = false): Promise<ArcadaApi> {
    return pede<ArcadaApi>('PUT', `/pacientes/${this.paciente}/arcada`, { versao, ...f }, { tentativas: 1, segura });
  }
  #agora(): Folha {
    return { dentes: enxuga(this.dentes), plano: this.plano };
  }
  async #confere(): Promise<void> {
    try {
      const a = await le<ArcadaApi>(`/pacientes/${this.paciente}/arcada`);
      // A nossa própria resposta que se perdeu não é conflito.
      if (igual({ dentes: a.dentes, plano: a.plano }, this.#agora())) this.#fila.resolve(a.versao, null);
      else this.outro = a;
    } catch {
      setTimeout(() => this.estado === 'conflito' && !this.outro && void this.#confere(), 4000);
    }
  }
  resolve(meu: boolean): void {
    const a = this.outro;
    if (!a) return;
    this.outro = null;
    if (!meu) this.#recebe(a);
    this.#fila.resolve(a.versao, meu ? this.#agora() : null);
  }

  /** Toda mudança passa por aqui: salva, e o recado traz Desfazer. */
  faz(novo: Partial<Folha>, texto: string): void {
    if (!this.podeMarcar) return;
    const antes = { dentes: this.dentes, plano: this.plano };
    this.#poe({ ...antes, ...novo });
    if (texto) avisos.mostra(texto, () => this.#poe(antes));
  }
  #poe(f: Folha): void {
    this.dentes = f.dentes;
    this.plano = f.plano;
    this.#fila.poe(this.#agora());
  }
  /** Mudou o que os dentes têm. O caminho que não serve mais sai do plano, e a tela conta que saiu. */
  anota(dentes: Dentes, texto = ''): void {
    const plano = doPlano(dentes, this.plano);
    const sairam = this.plano.filter((p) => !plano.includes(p)).map((p) => String(p.n));
    this.faz({ dentes, plano }, sairam.length ? `${texto && `${texto} `}O caminho do ${lista(sairam)} não serve mais e saiu do plano.` : texto);
  }
  marca(n: number, t: Dente): void {
    this.anota({ ...this.dentes, [n]: t });
  }
  escolhe(n: number, k: TipoCaminho): void {
    const antes = this.plano.find((p) => p.n === n);
    const tira = antes?.k === k;
    const plano = this.plano.filter((p) => p.n !== n);
    this.faz({ plano: tira ? plano : [...plano, novoPasso(uuid7(), n, k)] }, tira ? `${n} saiu do plano.` : `${n}, ${TRAT[k].nome.toLowerCase()}. ${k === 'espera' ? 'Fica anotado para rever.' : 'Está no plano.'}`);
  }
  muda(n: number, p: Partial<PassoArcada>): void {
    this.faz({ plano: this.plano.map((x) => (x.n === n ? { ...x, ...p } : x)) }, '');
  }
  caminhos(n: number): ReturnType<typeof caminhos> {
    return caminhos(n, this.dentes[n], this.dentes);
  }
  get versao(): number {
    return this.#fila.versao;
  }
  get pendente(): boolean {
    return this.#fila.pendente;
  }
  acorda(): void {
    this.#fila.acorda();
  }
  guardaTudo(): Promise<boolean> {
    return this.#fila.esvazia();
  }
  despede(): void {
    const f = this.#fila.resto();
    if (f) void this.#sobe(f, this.#fila.versao, true).catch(() => {});
  }
  larga(): void {
    const f = this.#fila;
    void f.esvazia().finally(() => f.encerra());
  }
}
