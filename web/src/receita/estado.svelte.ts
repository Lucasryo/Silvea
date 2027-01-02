import { ehErro, ErroApi, le, pede } from '../nucleo/api';
import { Fila, type EstadoFila } from '../nucleo/fila';
import { copia, igual, type Copia } from '../nucleo/guarda';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import { alta } from '../nucleo/tempo';
import type { AvisoReceita, Id, ItemReceita, Receita, TipoMedicamento } from '../nucleo/tipos';
import { aindaValem, doisDitos, ligaAvisos } from './avisa';
import { deNovo, fraseDe, itemDe, limpo as paraMandar, mesmaFrase, type Agora, type Escolha } from './frase';

/** Um item na tela. A chave não muda quando a ordem muda: é ela que liga o aviso ao remédio certo. `total`: o que a pessoa digitou, e 0 quando a conta é do servidor. */
export interface Linha extends ItemReceita { chave: string; total: number }
/** O que a pessoa toca no lugar de escrever. */
export type Campos = Partial<Pick<ItemReceita, 'dose' | 'vezes' | 'se_precisar' | 'dias' | 'continuo' | 'unidade'>>;
export interface Falta { chave: string; oque: string; texto: string }
const chave = (): string => uuid7();
const linhas = (v: ItemReceita[], semTipo: number[] = []): Linha[] => v.map((i, n) => ({ ...i, chave: chave(), total: 0, falta_tipo: semTipo.includes(n) }));
const limpo = ({ chave: _c, total: _t, ...i }: Linha): ItemReceita => paraMandar(i);
const SEM_LEITURA = { dose: null, vezes: null, se_precisar: false, dias: null, continuo: false };
/** Só o que a pessoa disse: o que o servidor leu e contou não faz uma receita diferente. */
const mesmos = (a: ItemReceita[], b: ItemReceita[]): boolean => {
  const so = (v: ItemReceita[], de: ItemReceita[]): unknown[] => v.map((i, n) => ({ ...limpo({ chave: '', total: 0, ...i }), ...(i.jeito === 'texto' && { ...SEM_LEITURA, unidade: '' }), tipo: i.tipo_dito ? i.tipo : '', ...((i.quantidade === null || de[n]?.quantidade === null) && { quantidade: null }) }));
  return a.length === b.length && igual(so(a, b), so(b, a));
};

/** Item sem nome ainda não é item: fica só na tela até a pessoa dizer o que é. */
const comNome = (v: Linha[]): Linha[] => v.filter((x) => x.nome.trim().length >= 2);

export class Receituario {
  dados = $state.raw<Receita>() as Receita;
  linhas = $state.raw<Linha[]>([]);
  avisos = $state.raw<(AvisoReceita & { chave: string })[]>([]);
  /** O que o servidor disse de cada item, na última vez que leu. */
  faltas = $state.raw<Falta[]>([]);
  desconhecidos = $state.raw<string[]>([]);
  soltos = $state.raw<string[]>([]);
  /** O papel diz outra coisa que a consulta, em qualquer palavra: quem assina vê as duas frases. */
  diferem = $state.raw<string[]>([]);
  estado = $state<EstadoFila>('salvo');
  salvoEm = $state(sessao.agora);
  recusa = $state('');
  /** Quem acha remédio dentro do jeito de tomar de outro. Desce com os nomes, depois da folha, e assinar espera por ele. */
  #le = $state.raw<typeof import('./outro') | null>(null);
  outro = $state.raw<Receita | null>(null);
  /** O atendimento dela foi marcado como paciente errado: o que o servidor disse. Daqui só se apaga. */
  errado = $state('');
  /** O item em que o servidor leu dois remédios no nome, e quais são. */
  #noNome = $state.raw<{ nome: string; dito: { um: string; outro: string } } | null>(null);
  readonly id: Id;
  minha = $derived.by(() => this.dados.situacao === 'rascunho' && sessao.pode('Prescrever') && this.dados.profissional.id === sessao.eu?.usuario.profissional_id);
  #fila: Fila<Linha[]>;
  #copia: Copia<Linha[]>;
  #tentou: Linha[] | null = null;

  constructor(r: Receita) {
    this.id = r.id;
    this.#desce().catch(() => {});
    this.#copia = copia(r.id, () => this.#fila.versao);
    this.#recebe(r);
    this.#fila = new Fila<Linha[]>(r.versao, {
      manda: (v, n) => this.#manda(v, n),
      entende: (e) => (ehErro(e, 'versao_antiga', 'assinada') ? 'conflito' : e instanceof ErroApi && (e.status === 0 || e.status >= 500) ? 'repete' : 'recusado'),
      muda: (e, erro) => {
        this.estado = e;
        if (e === 'salvo') this.salvoEm = sessao.agora;
        this.recusa = e === 'recusado' && erro instanceof ErroApi ? erro.message : '';
        if (e === 'conflito') void this.#confere();
      },
      guarda: this.#copia,
    });
    const g = this.minha ? this.#copia.antiga() : null;
    if (!g || mesmos(g.v, r.itens)) this.#copia.tira();
    else {
      this.linhas = g.v;
      if (g.versao === r.versao) this.#fila.poe(g.v);
      else {
        this.estado = 'conflito';
        this.outro = r;
      }
    }
  }
  #recebe(r: Receita): void {
    this.dados = r;
    this.linhas = linhas(r.itens, r.falta_tipo);
    this.#avisa(r, this.linhas);
  }
  #avisa(r: Receita, de: Linha[]): void {
    const daqui = (l: number[] = []): string[] => l.flatMap((n) => de[n]?.chave ?? []);
    this.avisos = ligaAvisos(r.avisos, de.map((x) => x.chave));
    this.faltas = (r.faltas ?? []).flatMap((f) => (de[f.item] ? [{ chave: de[f.item]!.chave, oque: f.oque, texto: f.texto }] : []));
    this.desconhecidos = daqui(r.desconhecidos);
    this.soltos = daqui(r.soltos);
    this.diferem = daqui(r.diferem);
  }
  async #manda(v: Linha[], versao: number, segura = false): Promise<{ versao: number }> {
    v = comNome(v);
    this.#tentou = v;
    const r = await pede<Receita>('PUT', `/receitas/${this.id}`, { versao, itens: v.map(limpo) }, { tentativas: 1, segura });
    this.#copia.remarca(r.versao);
    this.dados = r;
    this.#avisa(r, v);
    const veio = new Map(v.map((x, i) => [x.chave, { era: x, r: r.itens[i], falta: Boolean(r.falta_tipo?.includes(i)) }]));
    this.linhas = this.linhas.map((x) => {
      const q = veio.get(x.chave);
      if (!q?.r) return x;
      // O que ele leu e montou vale para o que subiu. Mudou no meio do caminho, a próxima resposta é que vale.
      if (q.era === x) return { ...x, ...q.r, total: x.total, falta_tipo: q.falta };
      return q.era.nome !== x.nome ? x : { ...x, ...(q.r.folha && { folha: q.r.folha }), ...(q.r.lista && { lista: q.r.lista }), falta_tipo: q.falta && !x.tipo_dito };
    });
    return r;
  }
  async #confere(): Promise<void> {
    try {
      const r = await le<Receita>(`/receitas/${this.id}`);
      const nossa = mesmos(r.itens, comNome(this.linhas)) || (this.#tentou && mesmos(r.itens, this.#tentou));
      if (r.situacao === 'rascunho' && nossa) {
        this.dados = r;
        this.#fila.resolve(r.versao, mesmos(r.itens, this.linhas) ? null : this.linhas);
      } else this.outro = r;
    } catch {
      setTimeout(() => this.estado === 'conflito' && !this.outro && void this.#confere(), 4000);
    }
  }
  resolve(ficaComOMeu: boolean): void {
    const r = this.outro;
    if (!r) return;
    this.outro = null;
    if (ficaComOMeu && r.situacao === 'rascunho') {
      this.dados = r;
      this.#fila.resolve(r.versao, this.linhas);
    } else {
      this.#recebe(r);
      this.#fila.resolve(r.versao, null);
    }
  }
  #muda(v: Linha[]): void {
    this.linhas = v;
    const tem = v.map((x) => x.chave);
    this.avisos = aindaValem(this.avisos, tem);
    this.faltas = this.faltas.filter((x) => tem.includes(x.chave));
    this.soltos = this.soltos.filter((x) => tem.includes(x));
    // Remédio sem nome ainda não é item: espera a pessoa escolher.
    this.#fila.poe(v);
  }
  poe(m: Escolha, como = ''): string {
    return this.poeItem(itemDe(m, como));
  }
  /** O item de outra receita, com a mesma frase. */
  repete(i: ItemReceita): string {
    return this.poeItem(deNovo(i));
  }
  /** O item entra inteiro, como está escrito. */
  poeItem(i: ItemReceita): string {
    const n: Linha = { ...i, chave: chave(), total: 0 };
    this.#muda([...this.linhas, n]);
    return n.chave;
  }
  mexe(k: string, p: Partial<Pick<ItemReceita, 'nome' | 'instrucao' | 'vezes' | 'se_precisar' | 'dias' | 'continuo'>>): void {
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...x, ...p } : x)));
  }
  /** O que a pessoa disse de um item mudou: o que o servidor leu e montou do que havia antes não vale mais. */
  #diz(k: string, p: (x: Linha) => Partial<Linha>): void {
    this.#muda(this.linhas.map((x) => {
      if (x.chave !== k) return x;
      const { no_papel: _p, ...y } = { ...x, ...p(x) };
      return { ...y, quantidade: y.total || null };
    }));
  }
  /** O mesmo lugar e o mesmo jeito de tomar, com outro remédio. */
  troca(k: string, m: Escolha): void {
    this.avisos = this.avisos.filter((a) => a.chave !== k);
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...itemDe(m, x.unidade === m.unidade ? fraseDe(x) : '', x.trecho), chave: k, total: 0 } : x)));
  }
  /** A frase da pessoa: o papel leva letra por letra. Apagou tudo, volta a ser de tocar. */
  escreve(k: string, frase: string): void {
    this.#diz(k, () => ({ ...SEM_LEITURA, jeito: frase ? 'texto' : 'campos', instrucao: frase }));
  }
  /** O que a pessoa tocou: o servidor monta a frase. O que ela tinha escrito só fica se já era observação. */
  toca(k: string, p: Campos): void {
    this.#diz(k, (x) => ({ ...(x.jeito === 'campos' ? {} : { ...SEM_LEITURA, instrucao: '' }), ...p, jeito: 'campos' }));
  }
  observa(k: string, nota: string): void {
    this.#diz(k, () => ({ instrucao: nota }));
  }
  /** A frase da consulta mudou, e vale a da receita: o item fica preso à de agora, ou a nenhuma. */
  prende(k: string, trecho: string): void {
    this.soltos = this.soltos.filter((x) => x !== k);
    this.#muda(this.linhas.map((x) => {
      if (x.chave !== k) return x;
      const { trecho: _t, ...y } = x;
      return trecho ? { ...y, trecho } : y;
    }));
  }
  /** Vale a da consulta: o item de agora entra no lugar. */
  refaz(k: string, i: ItemReceita): void {
    this.soltos = this.soltos.filter((x) => x !== k);
    this.avisos = this.avisos.filter((a) => a.chave !== k);
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...i, chave: k, total: 0 } : x)));
  }
  /** Os que a pessoa precisa escolher. O que só mudou em volta se prende sozinho. */
  confereSoltos(agora: (nome: string) => Agora | null): void {
    for (const k of this.soltos) {
      const x = this.linhas.find((y) => y.chave === k), a = x && agora(x.nome);
      if (a && mesmaFrase(x, a)) this.prende(k, a.trecho);
    }
  }
  conta(k: string, total: number): void {
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...x, total, quantidade: total || null } : x)));
  }
  /** O tipo que a pessoa tocou, no remédio que a Silvea não conhece. */
  dizTipo(k: string, tipo: TipoMedicamento): void {
    this.ajusta(k, { tipo, tipo_dito: true, falta_tipo: false });
  }
  /** O outro remédio que estava no jeito de tomar deste vira um item só dele, logo abaixo. */
  async separa(k: string): Promise<void> {
    const l = this.#le, dele = (x: Linha | undefined) => (x && l ? l.separaDele({ nome: x.nome, instrucao: fraseDe(x) }) : null);
    const de = this.linhas.find((x) => x.chave === k), dois = de && this.#dois(de);
    if (de && dois) return this.#parte(de, dois);
    const dito = dele(de)?.sai;
    if (!dito) return;
    const novo = await (await import('./cria')).itemDito({ nome: alta(dito.nome), como: dito.como, trecho: de?.trecho ?? '' });
    // O catálogo respondeu: a linha pode ter mudado enquanto isso.
    const n = this.linhas.findIndex((x) => x.chave === k), x = this.linhas[n];
    const s = dele(x);
    if (!x || !s || s.sai.nome !== dito.nome || s.sai.como !== dito.como) return;
    const fica = { ...itemDe({ id: x.medicamento_id, nome: x.nome, unidade: x.unidade, tipo: x.tipo, tipo_dito: x.tipo_dito }, s.fica, x.trecho), chave: x.chave, total: 0 };
    const sai = { ...novo, chave: chave(), total: 0 };
    this.#muda([...this.linhas.slice(0, n), fica, sai, ...this.linhas.slice(n + 1)]);
  }
  #dois(x: Linha): { um: string; outro: string } | null {
    if (x.medicamento_id || !this.#le) return null;
    const a = this.avisos.find((y) => y.chave === x.chave && y.id.startsWith('dois_no_nome:'));
    const dito = this.#noNome?.nome === x.nome ? this.#noNome.dito : a && doisDitos(a.texto);
    return this.#le.doisNoNome(x.nome, dito ?? undefined);
  }
  /** Cada nome no seu item. O jeito de tomar fica no primeiro: de quem ele era, quem escreveu confere. */
  async #parte(x: Linha, d: { um: string; outro: string }): Promise<void> {
    const { itemDito } = await import('./cria');
    const [um, outro] = await Promise.all([itemDito({ nome: alta(d.um), como: fraseDe(x), trecho: x.trecho ?? '' }), itemDito({ nome: alta(d.outro), como: '', trecho: x.trecho ?? '' })]);
    const n = this.linhas.findIndex((y) => y.chave === x.chave);
    if (this.linhas[n]?.nome !== x.nome) return;
    this.avisos = this.avisos.filter((a) => a.chave !== x.chave);
    this.#muda([...this.linhas.slice(0, n), { ...um, chave: x.chave, total: 0 }, { ...outro, chave: chave(), total: 0 }, ...this.linhas.slice(n + 1)]);
  }
  /** O remédio que está no jeito de tomar de outro, ou no nome dele: assim, a receita não assina. */
  get misturados(): { chave: string; nome: string; outro: string; noNome?: boolean }[] {
    const l = this.#le;
    if (!l || !this.minha || this.dados.cuidado) return [];
    return this.linhas.flatMap((x) => {
      const d = this.#dois(x);
      // Juntos por "+", pode ser um produto só: aí é pergunta, e não trava.
      if (d && !this.avisos.some((a) => a.chave === x.chave && a.id.startsWith('dois_no_nome:'))) return [{ chave: x.chave, nome: d.um, outro: d.outro, noNome: true }];
      const o = l.outroDentro({ nome: x.nome, instrucao: fraseDe(x) });
      return o ? [{ chave: x.chave, nome: x.nome, outro: alta(o.nome) }] : [];
    });
  }
  ajusta(k: string, p: Partial<Pick<ItemReceita, 'unidade' | 'tipo' | 'tipo_dito' | 'falta_tipo' | 'talonario'>>): void {
    this.#muda(this.linhas.map((x) => (x.chave === k ? { ...x, ...p } : x)));
  }
  tira(k: string): () => void {
    const antes = this.linhas;
    this.#muda(antes.filter((x) => x.chave !== k));
    return () => this.#muda(antes);
  }
  get faltando(): Linha[] {
    return this.linhas.filter((x) => this.faltas.some((f) => f.chave === x.chave) || (!fraseDe(x) && !x.dose && !x.vezes));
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
    const v = this.#fila.resto();
    if (v) void this.#manda(v, this.#fila.versao, true).catch(() => {});
  }
  larga(): void {
    const f = this.#fila;
    void f.esvazia().finally(() => f.encerra());
  }
  async #depois(r: Receita): Promise<void> {
    this.#recebe(r);
    this.#fila.resolve(r.versao, null);
  }
  async #desce(): Promise<void> {
    const m = await import('./separa');
    await m.prontos();
    this.#le = await import('./outro');
  }
  async assina(pin: string, cientes: { id: string; justificativa?: string }[]): Promise<void> {
    await this.#desce();
    const m = this.misturados[0];
    if (m) throw new ErroApi(422, 'remedio_dentro', m.noNome ? `Há dois remédios no nome: ${m.nome} e ${m.outro}. Separe antes de assinar.` : `${m.outro} está no jeito de tomar de ${m.nome}. Separe antes de assinar.`);
    if (!(await this.guardaTudo())) throw this.#porQueNaoFoi();
    try {
      await this.#depois(await pede<Receita>('POST', `/receitas/${this.id}/assinar`, { versao: this.#fila.versao, pin, cientes }, { repete: true }));
    } catch (e) {
      if (ehErro(e, 'paciente_errado') && e instanceof ErroApi) this.errado = e.message;
      if (ehErro(e, 'remedio_dentro') && e instanceof ErroApi) {
        const dito = doisDitos(e.message), x = this.linhas[Number(/^Item (\d+)/.exec(e.message)?.[1]) - 1];
        if (dito && x) this.#noNome = { nome: x.nome, dito };
      }
      // Apareceu alergia ou aviso novo entre abrir e assinar: mostra antes de deixar tentar de novo.
      if (ehErro(e, 'aviso_sem_ciencia', 'falta_justificativa', 'falta_tipo', 'alergia_no_texto', 'receita_mudou', 'trecho_sem_resposta')) await this.recarrega();
      // Já estava assinada: quase sempre foi este mesmo pedido, que valeu e a resposta se perdeu no caminho.
      if (!ehErro(e, 'assinada')) throw e;
      await this.#depois(await le<Receita>(`/receitas/${this.id}`));
    }
  }
  /** Por que ela ainda não está guardada, com o que a pessoa pode fazer. */
  #porQueNaoFoi(): ErroApi {
    if (this.estado === 'conflito') return new ErroApi(409, 'versao_antiga', 'Esta receita mudou em outra aba ou em outro computador. Feche esta janela e escolha qual das duas vale.');
    if (this.estado === 'recusado') return new ErroApi(422, 'nao_salva', this.recusa || 'A receita não foi salva. Confira os itens e tente de novo.');
    return new ErroApi(0, 'sem_conexao', 'A receita ainda não foi salva. Espere a conexão voltar.');
  }
  async cancela(pin: string, motivo: string): Promise<void> {
    await this.#depois(await pede<Receita>('POST', `/receitas/${this.id}/cancelar`, { versao: this.dados.versao, pin, motivo }));
  }
  async descarta(): Promise<void> {
    await pede('DELETE', `/receitas/${this.id}`, undefined, { repete: true });
    this.#fila.resolve(this.#fila.versao, null);
    this.#fila.encerra();
  }
  /** Busca os avisos de novo sem tirar o que a pessoa escreveu. */
  async recarrega(): Promise<void> {
    if (!(await this.guardaTudo())) return;
    const r = await le<Receita>(`/receitas/${this.id}`);
    if (this.pendente || !mesmos(r.itens, this.linhas)) return;
    this.dados = r;
    this.linhas = this.linhas.map((x, n) => ({ ...x, ...r.itens[n], total: x.total }));
    this.#avisa(r, this.linhas);
  }
}
