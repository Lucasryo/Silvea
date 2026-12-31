import { ehErro, ErroApi, le, pede } from '../nucleo/api';
import { Fila, type EstadoFila } from '../nucleo/fila';
import { copia, igual, type Copia } from '../nucleo/guarda';
import { sessao } from '../nucleo/sessao.svelte';
import type { Documento } from '../nucleo/tipos';
import { chave, clinico, valores } from './texto';

interface Folha { titulo: string; base: string; campos: Record<string, string> }

/** Um documento aberto. No rascunho, cada resposta salva sozinha e o servidor diz o que falta. */
export class Papelada {
  dados = $state.raw<Documento>() as Documento;
  folha = $state.raw<Folha>() as Folha;
  estado = $state<EstadoFila>('salvo');
  recusa = $state('');
  /** Quem pode escrever, emitir e cancelar. Documento clínico é só de quem assina. */
  minha = $derived.by(() => (clinico(this.dados) ? sessao.pode('Prescrever') && this.dados.profissional?.id === sessao.eu?.usuario.profissional_id : sessao.pode('ColherAssinaturaPaciente')));
  escreve = $derived.by(() => this.minha && this.dados.situacao === 'rascunho');
  /** O que o sistema preencheu, lido do texto pronto. O que a pessoa respondeu fica de fora: apagar tem que apagar. */
  sozinhos = $derived.by(() => Object.fromEntries(Object.entries(valores(this.dados.base, this.dados.texto)).filter(([c]) => !this.dados.campos[c])));
  #fila: Fila<Folha>;
  #copia: Copia<Folha>;

  constructor(d: Documento) {
    this.#copia = copia(d.id, () => this.#fila.versao);
    this.#recebe(d);
    this.#fila = new Fila<Folha>(d.versao, {
      manda: async (f, versao) => {
        const n = await this.#sobe(f, versao);
        this.dados = n;
        this.#copia.remarca(n.versao);
        return n;
      },
      entende: (e) => (e instanceof ErroApi && (e.codigo === 'versao_antiga' || e.codigo === 'emitido') ? 'conflito' : e instanceof ErroApi && (e.status === 0 || e.status >= 500) ? 'repete' : 'recusado'),
      muda: (e, erro) => {
        this.estado = e;
        this.recusa = e === 'recusado' && erro instanceof ErroApi ? erro.message : '';
        if (e === 'conflito') void this.#confere();
      },
      guarda: this.#copia,
    });
    const g = this.escreve ? this.#copia.antiga() : null;
    if (g && g.versao === d.versao && !igual(g.v, this.folha)) this.poe(g.v);
    else this.#copia.tira();
  }
  #recebe(d: Documento): void {
    this.dados = d;
    this.folha = { titulo: d.titulo, base: d.base, campos: d.campos };
  }
  #sobe(f: Folha, versao: number, segura = false): Promise<Documento> {
    return pede<Documento>('PUT', `/documentos/${this.dados.id}`, { versao, ...f }, { tentativas: 1, segura });
  }
  /** A nossa resposta perdida não é conflito. Se mudou mesmo, o que está aqui sobe por cima: só o dono escreve. */
  async #confere(): Promise<void> {
    try {
      const d = await le<Documento>(`/documentos/${this.dados.id}`);
      if (d.situacao !== 'rascunho') {
        this.#recebe(d);
        this.#fila.resolve(d.versao, null);
      } else {
        this.dados = d;
        const mesmo = igual(this.folha, { titulo: d.titulo, base: d.base, campos: d.campos });
        this.#fila.resolve(d.versao, mesmo ? null : this.folha);
      }
    } catch {
      setTimeout(() => this.estado === 'conflito' && void this.#confere(), 4000);
    }
  }
  poe(f: Partial<Folha>): void {
    this.folha = { ...this.folha, ...f };
    this.#fila.poe(this.folha);
  }
  responde(campo: string, v: string): void {
    const campos = { ...this.folha.campos };
    if (v.trim()) campos[chave(campo)] = v;
    else delete campos[chave(campo)];
    this.poe({ campos });
  }
  get pendente(): boolean {
    return this.#fila.pendente;
  }
  acorda(): void {
    this.#fila.acorda();
  }
  despede(): void {
    const f = this.#fila.resto();
    if (f) void this.#sobe(f, this.#fila.versao, true).catch(() => {});
  }
  larga(): void {
    const f = this.#fila;
    void f.esvazia().finally(() => f.encerra());
  }
  async guardaTudo(): Promise<void> {
    if (!(await this.#fila.esvazia())) throw new ErroApi(0, 'sem_conexao', this.recusa || 'O texto ainda não foi salvo. Espere a conexão voltar.');
  }
  async recarrega(): Promise<void> {
    if (this.pendente) return;
    const d = await le<Documento>(`/documentos/${this.dados.id}`);
    if (this.pendente || d.versao < this.dados.versao) return;
    this.#recebe(d);
    this.#fila.resolve(d.versao, null);
  }
  async emite(pin: string, cid: boolean): Promise<void> {
    await this.guardaTudo();
    await pede('POST', `/documentos/${this.dados.id}/emitir`, { versao: this.#fila.versao, pin, ...(cid && { cid_autorizado: true }) }, { repete: true }).catch((e: unknown) => {
      // Já estava emitido: quase sempre foi este mesmo pedido, que valeu e a resposta se perdeu no caminho.
      if (!ehErro(e, 'emitido')) throw e;
    });
    await this.recarrega();
  }
  async cancela(pin: string, motivo: string): Promise<void> {
    await pede('POST', `/documentos/${this.dados.id}/cancelar`, { versao: this.dados.versao, pin, motivo });
    await this.recarrega();
  }
}
