import { ehErro, ErroApi, le, pede } from '../nucleo/api';
import { copia, igual, type Copia } from '../nucleo/guarda';
import { sessao } from '../nucleo/sessao.svelte';
import type { Atendimento, Exame, Id, Marca } from '../nucleo/tipos';
import { Fila, type EstadoFila } from '../nucleo/fila';
import type { Ajuda } from '../ia/ajuda';
import { conta } from '../ia/pede.svelte';
import { vazia } from './evolucao';


export interface Folha { texto: string; marcas: Marca[]; exame: Exame }
const mesma = (a: Folha, b: Folha): boolean => a.texto === b.texto && igual(a.marcas, b.marcas) && igual(a.exame, b.exame);

/** O que pode ter sido feito na consulta que começou sem horário, e o que a recepção marcou no meio dela. */
interface Feito { nome: string; duracao_min: number; especialidade: string | null }
export interface Servicos { itens: (Feito & { id: Id })[]; marcado: (Feito & { tipo_id: Id; /** Já finalizado ou numa conta: não muda mais por aqui. */ fechado: boolean }) | null }

/** Um atendimento aberto na tela: o que a pessoa escreve, o que já subiu e o que ainda falta. */
export class Ficha {
  dados = $state.raw<Atendimento>() as Atendimento;
  texto = $state('');
  marcas = $state.raw<Marca[]>([]);
  exame = $state.raw<Exame>({});
  estado = $state<EstadoFila>('salvo');
  salvoEm = $state(sessao.agora);
  recusa = $state('');
  /** O que está no servidor quando os dois mudaram. */
  outro = $state.raw<Atendimento | null>(null);
  recuperou = $state(false);
  /** Nulo é que o servidor ainda não disse. */
  servicos = $state.raw<Servicos | null>(null);
  /** Pode escrever: é de quem atende e está aberto. */
  minha = $derived.by(() => this.dados?.situacao === 'aberto' && sessao.pode('EditarProntuario') && this.dados.profissional.id === sessao.eu?.usuario.profissional_id);
  #fila!: Fila<Folha>;
  #copia: Copia<Folha>;
  /** O que o servidor tem, para mandar só a parte que mudou. */
  #subiu!: Folha;
  #tentou: Folha | null = null;
  readonly id: Id;

  constructor(a: Atendimento) {
    this.id = a.id;
    this.#copia = copia(a.id, () => this.#fila.versao);
    this.#recebe(a);
    this.#fila = this.#novaFila(a.versao);
    if (this.minha) this.#recupera(a);
  }
  #recebe(a: Atendimento): void {
    this.dados = a;
    // Consulta aberta antes da caixa única guardou só os títulos: a caixa abre limpa.
    this.texto = a.situacao === 'aberto' && vazia(a.texto) ? '' : a.texto;
    this.marcas = a.marcas;
    this.exame = a.exame;
    this.#subiu = { texto: a.texto, marcas: a.marcas, exame: a.exame };
  }
  #novaFila(versao: number): Fila<Folha> {
    return new Fila<Folha>(versao, {
      manda: (f, v) => this.#manda(f, v),
      entende: (e) => (ehErro(e, 'versao_antiga', 'encerrado') ? 'conflito' : e instanceof ErroApi && (e.status === 0 || e.status >= 500) ? 'repete' : 'recusado'),
      muda: (e, erro) => {
        this.estado = e;
        if (e === 'salvo') this.salvoEm = sessao.agora;
        this.recusa = e === 'recusado' && erro instanceof ErroApi ? erro.message : '';
        if (e === 'conflito') void this.#confere();
      },
      guarda: this.#copia,
    });
  }
  async #manda(f: Folha, versao: number, segura = false): Promise<{ versao: number }> {
    this.#tentou = f;
    const muda: Partial<Folha> = {};
    if (f.texto !== this.#subiu.texto) muda.texto = f.texto;
    if (!igual(f.marcas, this.#subiu.marcas)) muda.marcas = f.marcas;
    if (!igual(f.exame, this.#subiu.exame)) muda.exame = f.exame;
    // Escreveu e apagou antes de subir: não há o que mandar.
    if (!Object.keys(muda).length) return { versao };
    const r = await pede<{ versao: number }>('PUT', `/atendimentos/${this.id}/rascunho`, { versao, ...muda }, { tentativas: 1, segura });
    this.#subiu = f;
    // Já escreveu mais enquanto subia: a cópia local passa a valer sobre a versão nova.
    this.#copia.remarca(r.versao);
    return r;
  }
  /** Versão antiga nem sempre é outra pessoa: pode ser a nossa própria resposta que se perdeu. */
  async #confere(): Promise<void> {
    try {
      const a = await le<Atendimento>(`/atendimentos/${this.id}`);
      if (a.situacao !== 'aberto') {
        this.outro = a;
        return;
      }
      const la: Folha = { texto: a.texto, marcas: a.marcas, exame: a.exame };
      const aqui = this.#agora();
      if (mesma(la, aqui) || (this.#tentou && mesma(la, this.#tentou))) {
        this.#subiu = la;
        this.#fila.resolve(a.versao, mesma(la, aqui) ? null : aqui);
      } else this.outro = a;
    } catch {
      setTimeout(() => this.estado === 'conflito' && !this.outro && void this.#confere(), 4000);
    }
  }
  /** Fica com o que a pessoa escolheu. O outro texto só some depois disso. */
  resolve(f: Folha | null): void {
    const a = this.outro;
    if (!a) return;
    this.outro = null;
    if (!f || a.situacao !== 'aberto') {
      this.#recebe(a);
      this.#fila.resolve(a.versao, null);
      return;
    }
    this.#subiu = { texto: a.texto, marcas: a.marcas, exame: a.exame };
    this.texto = f.texto;
    this.marcas = f.marcas;
    this.exame = f.exame;
    this.#fila.resolve(a.versao, f);
  }
  #recupera(a: Atendimento): void {
    const g = this.#copia.antiga();
    if (!g || mesma(g.v, a)) return this.#copia.tira();
    this.texto = vazia(g.v.texto) ? '' : g.v.texto;
    this.marcas = g.v.marcas;
    this.exame = g.v.exame;
    this.recuperou = true;
    if (g.versao === a.versao) this.#fila.poe(this.#agora());
    else {
      this.estado = 'conflito';
      this.outro = a;
    }
  }
  #agora(): Folha {
    return { texto: this.texto, marcas: this.marcas, exame: this.exame };
  }
  agora(): Folha {
    return this.#agora();
  }
  escreve(t: string): void {
    this.texto = t;
    this.#fila.poe(this.#agora());
  }
  marca(m: Marca[]): void {
    this.marcas = m;
    this.#fila.poe(this.#agora());
  }
  examina(e: Exame): void {
    this.exame = e;
    this.#fila.poe(this.#agora());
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
  /** A aba está fechando: manda sem esperar resposta. A cópia da sessão continua até confirmar. */
  despede(): void {
    const f = this.#fila.resto();
    if (f) void this.#manda(f, this.#fila.versao, true).catch(() => {});
  }
  async buscaServicos(): Promise<void> {
    this.servicos = await le<Servicos>(`/atendimentos/${this.id}/servicos`);
  }
  /** `servico` só conta quando a consulta começou sem horário. Devolve o nome do serviço da recepção, se ele valeu no lugar deste. */
  /** Como a evolução saiu assinada, logo depois de encerrar: com o certificado, ou à mão e por quê. */
  caneta = $state.raw<{ digital: boolean; aviso: string | null } | null>(null);
  async encerra(pin: string, servico: Id | '' = '', receitasVistas = false): Promise<string | null> {
    if (!(await this.guardaTudo())) throw new ErroApi(0, 'sem_conexao', 'O texto ainda não foi salvo. Espere a conexão voltar.');
    const r = await pede<{ valeu_o_marcado?: string | null; digital?: boolean; aviso_certificado?: string | null }>('POST', `/atendimentos/${this.id}/encerrar`, { versao: this.#fila.versao, pin, ...(servico && { tipo_id: servico }), ...(receitasVistas && { receitas_vistas: true }) }, { repete: true }).catch((e: unknown) => {
      // Já estava encerrado: quase sempre foi este mesmo pedido, que valeu e a resposta se perdeu no caminho. Era o que a pessoa queria.
      if (ehErro(e, 'encerrado')) return null;
      throw e;
    });
    if (r) this.caneta = { digital: r.digital === true, aviso: r.aviso_certificado ?? null };
    await this.recarrega();
    return r?.valeu_o_marcado ?? null;
  }
  async recarrega(): Promise<void> {
    const a = await le<Atendimento>(`/atendimentos/${this.id}`);
    if (this.pendente) return void (this.dados = { ...this.dados, alergias: a.alergias, alergia_perguntada: a.alergia_perguntada, alergias_contadas: a.alergias_contadas, alergias_escritas: a.alergias_escritas ?? [], alergia_negada_no_texto: a.alergia_negada_no_texto ?? null, receitas: a.receitas, ajuda_ia: a.ajuda_ia, ajuda_ia_contada_em: a.ajuda_ia_contada_em });
    this.#recebe(a);
    this.#fila.resolve(a.versao, null);
  }
  /** O que o prontuário passou a dizer da ajuda da IA. Não mexe no texto nem na versão. */
  ajudou(a: Ajuda): void {
    this.dados = { ...this.dados, ajuda_ia: a.ajuda_ia, ajuda_ia_contada_em: a.ajuda_ia_contada_em };
  }
  async contaDaIa(contada: boolean): Promise<void> {
    this.ajudou(await conta(this.id, contada));
  }
  larga(): void {
    const f = this.#fila;
    void f.esvazia().finally(() => f.encerra());
  }
}
