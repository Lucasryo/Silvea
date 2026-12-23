import { ehErro, ErroApi, le, pede, recado, semConexao } from '../../nucleo/api';
import { Fila, type EstadoFila } from '../../nucleo/fila';
import { uuid7 } from '../../nucleo/id';
import { igual } from '../../nucleo/igual';
import { sessao } from '../../nucleo/sessao.svelte';
import type { Dia, Id } from '../../nucleo/tipos';
import { abre, esquece, guarda, type Guardada } from './cofre';
import { contaDe, itensDe, junta, limpas, porItem, sobrou, type Choque, type Escrito, type Respostas } from './regra';
import type { Empresa, Pendencia, Resposta, Roteiro, Visita } from './tipos';

const escrito = (v: Visita): Escrito => ({ dia: v.dia, respostas: porItem(v.respostas), texto: v.texto ?? '' });
const limpo = (e: Escrito): Escrito => ({ ...e, respostas: porItem(limpas(e.respostas)) });

/** Começa a visita. Sem internet ela nasce no aparelho, com o mesmo id que o servidor vai receber depois. */
export async function comeca(e: Pick<Empresa, 'id' | 'nome'>, dia: Dia, r: Roteiro, id: Id = uuid7()): Promise<Id> {
  try {
    const v = await pede<Visita>('POST', `/empresas/${e.id}/visitas`, { id, dia, roteiro: r.id }, { repete: true, tentativas: 2 });
    guarda(id, { v, base: escrito(v), meu: null, nasce: null, antes: null });
  } catch (x) {
    if (!semConexao(x)) throw x;
    const v: Visita = { id, empresa: { id: e.id, nome: e.nome }, dia, roteiro: r, situacao: 'rascunho', respostas: [], texto: '', conta: contaDe(r, {}), anterior: null, pendencias: [], por: { nome: sessao.eu!.usuario.nome, conselho: null }, fechada_em: null, versao: 0 };
    if (!guarda(id, { v, base: escrito(v), meu: escrito(v), nasce: { empresa: e.id, roteiro: r.id }, antes: null })) throw x;
  }
  return id;
}

/** A visita na mão: responde na hora, guarda no aparelho e sobe quando dá. */
export class Vistoria {
  readonly id: Id;
  v = $state.raw<Visita | null>(null);
  r = $state<Respostas>({});
  texto = $state('');
  dia = $state<Dia>('');
  antes = $state.raw<Respostas | null>(null);
  estado = $state<EstadoFila>('salvo');
  recusa = $state('');
  erro = $state('');
  /** Itens que dois aparelhos responderam diferente. Vale o daqui até a pessoa escolher. */
  choques = $state.raw<Choque[]>([]);
  /** A visita fechou em outro aparelho e isto daqui ficou de fora. */
  sobras = $state.raw<Choque[]>([]);
  /** O aparelho não deixa guardar: a pessoa precisa saber antes de fechar a página. */
  semGaveta = $state(false);
  #base: Escrito = { dia: '', respostas: {}, texto: '' };
  #tentou: Escrito | null = null;
  #nasce: Guardada['nasce'] = null;
  #fila: Fila<Escrito> | null = null;
  readonly conta = $derived.by(() => (!this.v ? null : this.v.situacao === 'fechada' ? this.v.conta : contaDe(this.v.roteiro, this.r)));
  readonly ids = $derived(this.v ? itensDe(this.v.roteiro).map((i) => i.id) : []);

  constructor(id: Id) {
    this.id = id;
  }
  async busca(): Promise<void> {
    this.erro = '';
    const g = abre(this.id);
    // O que está no aparelho aparece já: em pé na cozinha ninguém espera a rede desistir.
    if (g) this.#recebe(g.v, g);
    if (g?.nasce) return void this.#fila!.poe(this.#agora());
    try {
      const v = await le<Visita>(`/visitas-tecnicas/${this.id}`, { tentativas: g ? 1 : 3 });
      // Respondeu enquanto a rede não vinha: a fila já cuida, e a versão antiga se junta sozinha.
      if (g && this.#fila?.pendente) return;
      if (g?.meu) this.#junta(v, g.meu, g.base);
      else this.#recebe(v, null);
      void this.#deAntes();
    } catch (e) {
      if (ehErro(e, 'nao_encontrado')) this.#sumiu();
      else if (!g) this.erro = recado(e);
      else if (g.meu) this.#fila!.poe(this.#agora());
    }
  }
  /** Apagada em outro aparelho, ou desfeita logo depois de começar: não há onde guardar, e insistir seria mentir. */
  #sumiu(): void {
    this.#fila?.encerra();
    this.#fila = null;
    esquece(this.id);
    this.v = null;
    this.erro = 'Esta visita não existe mais. Ela foi apagada ou desfeita.';
  }
  #poe(e: Escrito): void {
    this.dia = e.dia;
    this.r = structuredClone(e.respostas);
    this.texto = e.texto;
  }
  #recebe(v: Visita, g: Guardada | null): void {
    this.v = v;
    this.#base = g?.base ?? escrito(v);
    this.#nasce = g?.nasce ?? null;
    this.antes = g?.antes ?? this.antes;
    this.#poe(g?.meu ?? escrito(v));
    this.#fila?.encerra();
    this.#fila = null;
    if (v.situacao === 'fechada') return esquece(this.id);
    this.#fila = this.#nova(v.versao);
    this.#guarda(g?.meu ?? null);
  }
  #nova(versao: number): Fila<Escrito> {
    return new Fila<Escrito>(versao, {
      manda: (e) => this.#manda(e),
      entende: (e) => (ehErro(e, 'versao_antiga', 'ja_fechada') ? 'conflito' : e instanceof ErroApi && (e.status === 0 || e.status === 401 || e.status >= 500) ? 'repete' : 'recusado'),
      muda: (s, e) => {
        if (s === 'recusado' && ehErro(e, 'nao_encontrado')) return this.#sumiu();
        this.estado = s;
        this.recusa = s === 'recusado' ? recado(e) : '';
        if (s === 'conflito') void this.#confere();
      },
      guarda: { le: () => abre(this.id)?.meu ?? null, poe: (e) => this.#guarda(e), tira: () => this.#guarda(null) },
    });
  }
  #guarda(meu: Escrito | null): void {
    if (this.v) this.semGaveta = !guarda(this.id, { v: this.v, base: this.#base, meu, nasce: this.#nasce, antes: this.antes });
  }
  #agora(): Escrito {
    return { dia: this.dia, respostas: $state.snapshot(this.r) as Respostas, texto: this.texto };
  }
  async #manda(e: Escrito): Promise<{ versao: number }> {
    if (this.#nasce) {
      const v = await pede<Visita>('POST', `/empresas/${this.#nasce.empresa}/visitas`, { id: this.id, dia: this.v!.dia, roteiro: this.#nasce.roteiro }, { tentativas: 1 });
      this.#nasce = null;
      this.v = v;
      this.#base = escrito(v);
      this.#guarda(e);
      void this.#deAntes();
    }
    const vai = limpo(e);
    this.#tentou = vai;
    const v = await pede<Visita>('PUT', `/visitas-tecnicas/${this.id}`, { versao: this.v!.versao, dia: vai.dia, respostas: limpas(vai.respostas), texto: vai.texto }, { tentativas: 1 });
    this.v = v;
    this.#base = escrito(v);
    return { versao: v.versao };
  }
  /** Versão antiga nem sempre é outra pessoa: pode ser a nossa própria resposta que se perdeu no caminho. */
  async #confere(): Promise<void> {
    try {
      this.#junta(await le<Visita>(`/visitas-tecnicas/${this.id}`), this.#agora(), this.#base);
    } catch {
      setTimeout(() => this.estado === 'conflito' && void this.#confere(), 4000);
    }
  }
  #junta(v: Visita, meu: Escrito, base: Escrito): void {
    const dele = escrito(v), daqui = limpo(meu);
    if (v.situacao === 'fechada') {
      this.sobras = sobrou(daqui, dele);
      this.estado = 'salvo';
      return this.#recebe(v, null);
    }
    const nosso = this.#tentou && igual(limpas(this.#tentou.respostas), limpas(dele.respostas)) && this.#tentou.texto === dele.texto;
    const { fica, choques } = junta(nosso ? this.#tentou! : base, daqui, dele);
    this.v = v;
    this.#base = dele;
    this.choques = [...this.choques.filter((c) => !choques.some((x) => x.item === c.item)), ...choques];
    this.#poe(fica);
    this.#fila ??= this.#nova(v.versao);
    this.#fila.resolve(v.versao, igual(limpo(fica), dele) ? null : fica);
  }
  /** O que estava errado da outra vez. É enfeite útil: sem ele a visita anda do mesmo jeito. */
  async #deAntes(): Promise<void> {
    const a = this.v?.anterior;
    if (!a || this.antes) return;
    try {
      this.antes = porItem((await le<Visita>(`/visitas-tecnicas/${a.id}`)).respostas);
      this.#guarda(this.#fila?.pendente ? this.#agora() : null);
    } catch {
      /* fica sem comparação até a próxima vez */
    }
  }
  #mexeu(): void {
    this.#fila?.poe(this.#agora());
  }
  responde(item: string, muda: Partial<Omit<Resposta, 'item_id'>>): void {
    this.r[item] = { ...(this.r[item] ?? { item_id: item, vale: 'sim', nota: null, quem: null, ate: null }), ...muda };
    this.#mexeu();
  }
  tira(itens: string[]): void {
    for (const i of itens) delete this.r[i];
    this.#mexeu();
  }
  escreve(t: string): void {
    this.texto = t;
    this.#mexeu();
  }
  mudaDia(d: Dia): void {
    this.dia = d;
    this.#mexeu();
  }
  escolhe(c: Choque, qual: 'meu' | 'dele'): void {
    this.choques = this.choques.filter((x) => x !== c);
    if (qual === 'meu') return;
    if (c.dele) this.r[c.item] = { ...c.dele };
    else delete this.r[c.item];
    this.#mexeu();
  }
  trocaPendencia(p: Pendencia): void {
    if (!this.v) return;
    this.v = { ...this.v, pendencias: this.v.pendencias.map((x) => (x.id === p.id ? p : x)) };
    this.#guarda(this.#fila?.pendente ? this.#agora() : null);
  }
  get pendente(): boolean {
    return this.#fila?.pendente ?? false;
  }
  acorda(): void {
    this.#fila?.acorda();
  }
  tudoLa(): Promise<boolean> {
    return this.#fila?.esvazia() ?? Promise.resolve(true);
  }
  async #certa(): Promise<number> {
    if (await this.tudoLa()) return this.v!.versao;
    throw new ErroApi(0, 'sem_conexao', this.estado === 'recusado' ? this.recusa : 'O que você respondeu ainda não subiu. Fica guardado aqui: tente de novo quando a internet voltar.');
  }
  async fecha(pin: string): Promise<void> {
    const versao = await this.#certa();
    try {
      this.#recebe(await pede<Visita>('POST', `/visitas-tecnicas/${this.id}/fechar`, { versao, pin }), null);
    } catch (e) {
      // A resposta se perdeu, mas fechou: a segunda vez encontra a visita fechada, e isso não é erro.
      if (!ehErro(e, 'ja_fechada')) throw e;
      this.#recebe(await le<Visita>(`/visitas-tecnicas/${this.id}`), null);
    }
  }
  async apaga(): Promise<void> {
    if (!this.#nasce) await pede('DELETE', `/visitas-tecnicas/${this.id}`, { versao: await this.#certa() });
    this.#fila?.encerra();
    this.#fila = null;
    esquece(this.id);
  }
  /** Sair da tela não perde nada: manda o que der, e o resto espera no aparelho. */
  larga(): void {
    const f = this.#fila;
    void f?.esvazia().finally(() => f.encerra());
  }
}
