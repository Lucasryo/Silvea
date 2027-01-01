import { ehErro, ErroApi, le, pede } from '../nucleo/api';
import { Fila, type EstadoFila } from '../nucleo/fila';
import { copia, igual, type Copia } from '../nucleo/guarda';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import type { Id, Infusao, Instante, ItemInfusao } from '../nucleo/tipos';
import { aindaValem, ligaAvisos } from '../receita/avisa';
import { faltaNoItem, limpo, novoItem } from './conta';

interface Escrita { indicacao: string; orientacao: string; inicio: Instante | null; itens: ItemInfusao[] }
const escrita = (f: Escrita): Escrita => ({ indicacao: f.indicacao, orientacao: f.orientacao, inicio: f.inicio, itens: f.itens.map(limpo) });
/** A hora volta do servidor em outro formato: compara o instante. */
const mesma = (a: Escrita, b: Escrita): boolean => igual({ ...escrita(a), inicio: a.inicio && Date.parse(a.inicio) }, { ...escrita(b), inicio: b.inicio && Date.parse(b.inicio) });

/** Uma folha aberta: o rascunho salva sozinho, e os avisos são os que o servidor devolve a cada gravação. */
export class Folha {
  dados = $state.raw<Infusao>() as Infusao;
  f = $state.raw<Escrita>() as Escrita;
  estado = $state<EstadoFila>('salvo');
  recusa = $state('');
  dono = $derived.by(() => sessao.pode('Prescrever') && this.dados.profissional.id === sessao.eu?.usuario.profissional_id);
  /** Quem pode checar, menos a própria folha: são duas pessoas. */
  podeChecar = $derived.by(() => !this.dono && sessao.pode('ChecarInfusao'));
  escreve = $derived.by(() => this.dono && this.dados.situacao === 'rascunho');
  avisos = $state.raw<(Infusao['avisos'][number] & { chave: Id })[]>([]);
  faltando = $derived.by(() => this.f.itens.filter((i) => faltaNoItem(i)));
  #fila: Fila<Escrita>;
  #copia: Copia<Escrita>;

  constructor(d: Infusao) {
    this.#copia = copia(d.id, () => this.#fila.versao);
    this.#recebe(d);
    this.#fila = new Fila<Escrita>(d.versao, {
      manda: (f, versao) => this.#manda(f, versao),
      entende: (e) => (ehErro(e, 'versao_antiga', 'assinada') ? 'conflito' : e instanceof ErroApi && (e.status === 0 || e.status >= 500) ? 'repete' : 'recusado'),
      muda: (e, erro) => {
        this.estado = e;
        this.recusa = e === 'recusado' && erro instanceof ErroApi ? erro.message : '';
        if (e === 'conflito') void this.#confere();
      },
      guarda: this.#copia,
    });
    const g = this.escreve ? this.#copia.antiga() : null;
    if (g && g.versao === d.versao && !mesma(g.v, this.f)) this.poe(g.v);
    else this.#copia.tira();
  }
  #recebe(d: Infusao): void {
    this.dados = d;
    this.f = escrita(d);
    this.#avisa(d, d.itens);
  }
  #avisa(d: Infusao, de: ItemInfusao[]): void {
    this.avisos = ligaAvisos(d.avisos, de.map((i) => i.id));
  }
  async #manda(f: Escrita, versao: number, segura = false): Promise<Infusao> {
    const d = await pede<Infusao>('PUT', `/infusoes/${this.dados.id}`, { versao, ...escrita(f) }, { tentativas: 1, segura });
    this.#copia.remarca(d.versao);
    this.dados = d;
    this.#avisa(d, f.itens);
    return d;
  }
  /** Só quem escreveu mexe no rascunho: se não foi assinada, vale o que está nesta tela. */
  async #confere(): Promise<void> {
    try {
      const d = await le<Infusao>(`/infusoes/${this.dados.id}`);
      if (d.situacao !== 'rascunho') {
        this.#recebe(d);
        this.#fila.resolve(d.versao, null);
      } else {
        this.dados = d;
        this.#fila.resolve(d.versao, mesma(d, this.f) ? null : this.f);
      }
    } catch {
      setTimeout(() => this.estado === 'conflito' && void this.#confere(), 4000);
    }
  }
  poe(p: Partial<Escrita>): void {
    this.f = { ...this.f, ...p };
    this.avisos = aindaValem(this.avisos, this.f.itens.map((i) => i.id));
    this.#fila.poe(this.f);
  }
  muda(id: Id, p: Partial<ItemInfusao>): void {
    this.poe({ itens: this.f.itens.map((i) => (i.id === id ? { ...i, ...p } : i)) });
  }
  /** O que é só se precisar fica no fim: a ordem da lista é a ordem da poltrona. */
  inclui(m: { id: Id | null; nome: string }, base: Partial<ItemInfusao> = {}): Id {
    const n = { ...novoItem(uuid7(), m), ...base, id: uuid7(), medicamento_id: m.id, medicamento: m.nome };
    const k = n.se_necessario ? -1 : this.f.itens.findIndex((i) => i.se_necessario);
    this.poe({ itens: k < 0 ? [...this.f.itens, n] : this.f.itens.toSpliced(k, 0, n) });
    return n.id;
  }
  troca(id: Id, m: { id: Id | null; nome: string }): void {
    this.avisos = this.avisos.filter((a) => a.chave !== id);
    // Outro remédio pede outra dose e outro preparo: nada é copiado.
    this.poe({ itens: this.f.itens.map((i) => (i.id === id ? { ...novoItem(i.id, m), espera_min: i.espera_min, se_necessario: i.se_necessario } : i)) });
  }
  anda(id: Id, p: -1 | 1): void {
    const l = [...this.f.itens];
    const k = l.findIndex((i) => i.id === id);
    if (!l[k + p]) return;
    [l[k], l[k + p]] = [l[k + p]!, l[k]!];
    this.poe({ itens: l });
  }
  tira(id: Id): () => void {
    const antes = this.f.itens;
    this.poe({ itens: antes.filter((i) => i.id !== id) });
    return () => this.poe({ itens: antes });
  }
  get pendente(): boolean {
    return this.#fila.pendente;
  }
  acorda(): void {
    this.#fila.acorda();
  }
  despede(): void {
    const f = this.#fila.resto();
    if (f) void this.#manda(f, this.#fila.versao, true).catch(() => {});
  }
  larga(): void {
    const f = this.#fila;
    void f.esvazia().finally(() => f.encerra());
  }
  async recarrega(): Promise<void> {
    if (this.pendente) return;
    const d = await le<Infusao>(`/infusoes/${this.dados.id}`);
    if (!this.pendente && d.versao >= this.dados.versao) this.vale(d);
  }
  vale(d: Infusao): void {
    this.#recebe(d);
    this.#fila.resolve(d.versao, null);
  }
  async assina(pin: string, cientes: { id: string; justificativa?: string }[]): Promise<void> {
    if (!(await this.#fila.esvazia())) throw new ErroApi(0, 'sem_conexao', this.recusa || 'A folha ainda não foi salva. Espere a conexão voltar.');
    try {
      this.vale(await pede<Infusao>('POST', `/infusoes/${this.dados.id}/assinar`, { versao: this.#fila.versao, pin, cientes }, { repete: true }));
    } catch (e) {
      // Apareceu alergia entre abrir e assinar: mostra antes de deixar tentar de novo.
      if (ehErro(e, 'aviso_sem_ciencia', 'falta_justificativa')) await this.recarrega();
      // Já estava assinada: quase sempre foi este mesmo pedido, que valeu e a resposta se perdeu no caminho.
      if (!ehErro(e, 'assinada')) throw e;
      await this.recarrega();
    }
  }
  /** Passo da folha assinada. Se alguém mexeu no meio, relê e tenta uma vez. */
  async passo(caminho: string, corpo: object, metodo: 'POST' | 'PUT' = 'POST'): Promise<void> {
    const vai = (): Promise<Infusao> => pede<Infusao>(metodo, `/infusoes/${this.dados.id}/${caminho}`, { versao: this.dados.versao, ...corpo });
    try {
      this.vale(await vai());
    } catch (e) {
      if (!ehErro(e, 'versao_antiga')) throw e;
      await this.recarrega();
      this.vale(await vai());
    }
  }
  /** Leva `id` nosso: repetir por queda de rede não checa duas vezes. */
  async checa(c: { id: Id; item_id: Id; tipo: 'feito' | 'nao_feito'; hora?: Instante; motivo?: string; corrige?: Id; correcao?: string }): Promise<void> {
    this.vale(await pede<Infusao>('POST', `/infusoes/${this.dados.id}/checagens`, c, { repete: true }));
  }
}
