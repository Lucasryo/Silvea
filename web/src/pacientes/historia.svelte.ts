import { agenda } from '../agenda/estado.svelte';
import type { OrcamentoCurto } from '../dinheiro/tipos';
import { ehErro, le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { partes } from '../nucleo/tempo';
import type { Alergia, AlergiaEscrita, AlergiasDele, Negada, Perguntada, Dia, DocumentoCurto, Id, Instante, Lista, Paciente, PassoDaLinha } from '../nucleo/tipos';
import type { Anexo, Exame } from './exames';
import { daLinha, dasInfusoes, dosArquivos, dosExames, dosHorarios, dosMovimentos, dosOrcamentos, dosPapeis, junta, type Evento, type FolhaCurta, type Fonte, type Movimento } from './historia';

const dia = (q: Instante): Dia => partes(q, sessao.fuso).dia;
type NomeFonte = 'linha' | 'documentos' | 'exames' | 'arquivos' | 'orcamentos' | 'movimentos' | 'infusoes';
/** O servidor pode ainda não ter esta rota. Uma resposta basta para a sessão inteira não perguntar de novo. */
let semMovimentos = false;

/**
 * A história de uma pessoa, juntada de vários lugares. O que é prontuário só é pedido depois que alguém decide abrir:
 * cada abertura fica no histórico com nome e hora.
 */
export class Historia {
  readonly id: Id;
  /** O prontuário está aberto nesta sessão. */
  aberto = $state(false);
  abrindo = $state(false);
  erro = $state('');
  alergias = $state.raw<Alergia[]>([]);
  perguntada = $state.raw<Perguntada | null>(null);
  /** O que está escrito em algum texto da pessoa: a alergia que a ficha não tem, e o dia em que negou. */
  escritas = $state.raw<AlergiaEscrita[]>([]);
  negada = $state.raw<Negada | null>(null);
  /** A alergia aparece mesmo com o prontuário fechado. `falhou` é diferente de não ter. */
  leuAlergias = $state<'' | 'sim' | 'falhou'>('');
  passos = $state.raw<PassoDaLinha[]>([]);
  arquivos = $state.raw<Anexo[]>([]);
  #f = $state.raw<Partial<Record<NomeFonte, Fonte & { cursor: string | null }>>>({});
  prontas = $state(0);

  constructor(id: Id) {
    this.id = id;
  }
  readonly mais = $derived(Object.values(this.#f).some((f) => f.mais));
  readonly eventos = $derived(this.#ligaPasta(junta(Object.values(this.#f))));
  /** Quem escreveu vem só com o nome: a cor da pasta sai de quem é na agenda. */
  #ligaPasta(l: Evento[]): Evento[] {
    const m = new Map(agenda.profissionais.flatMap((p) => [[p.nome, p.id], [p.curto, p.id]] as const));
    return l.map((e) => (e.prof || !e.quem || !m.has(e.quem) ? e : { ...e, prof: m.get(e.quem)! }));
  }
  #poe(n: NomeFonte, eventos: Evento[], cursor: string | null, soma: boolean): void {
    this.#f = { ...this.#f, [n]: { eventos: soma ? [...(this.#f[n]?.eventos ?? []), ...eventos] : eventos, mais: Boolean(cursor), cursor } };
  }
  async #pega<T>(n: NomeFonte, caminho: string, vira: (l: T[]) => Evento[], cursor: string | null, guarda?: (l: T[]) => void): Promise<void> {
    const r = await le<Lista<T>>(`${caminho}${cursor ? `${caminho.includes('?') ? '&' : '?'}cursor=${encodeURIComponent(cursor)}` : ''}`);
    guarda?.(r.itens);
    this.#poe(n, vira(r.itens), r.cursor ?? null, Boolean(cursor));
  }
  readonly #busca: Record<NomeFonte, (cursor: string | null) => Promise<void>> = {
    linha: (c) => this.#pega<PassoDaLinha>('linha', `/pacientes/${this.id}/linha`, (l) => daLinha(l, dia), c, (l) => (this.passos = c ? [...this.passos, ...l] : l)),
    documentos: (c) => this.#pega<DocumentoCurto>('documentos', `/documentos?paciente_id=${this.id}`, (l) => dosPapeis(l, dia), c),
    exames: (c) => this.#pega<Exame>('exames', `/pacientes/${this.id}/exames`, dosExames, c),
    infusoes: (c) => this.#pega<FolhaCurta>('infusoes', `/infusoes?paciente_id=${this.id}`, (l) => dasInfusoes(l, dia), c),
    arquivos: (c) => this.#pega<Anexo>('arquivos', `/pacientes/${this.id}/anexos`, (l) => dosArquivos(l, dia), c, (l) => (this.arquivos = c ? [...this.arquivos, ...l] : l)),
    orcamentos: (c) => this.#pega<OrcamentoCurto>('orcamentos', `/orcamentos?paciente_id=${this.id}`, (l) => dosOrcamentos(l, dia), c),
    movimentos: async (c) => {
      if (semMovimentos) return;
      try {
        await this.#pega<Movimento>('movimentos', `/pacientes/${this.id}/movimentos`, (l) => dosMovimentos(l, dia), c);
      } catch (e) {
        if (!ehErro(e, 'nao_encontrado')) throw e;
        semMovimentos = true;
      }
    },
  };
  /** Os horários que a agenda já tem na memória aparecem na hora, sem esperar a rede. */
  daAgenda(p: Paciente): void {
    const m = new Map([...agenda.comps.values()].filter((c) => c.paciente.id === this.id).map((c) => [c.id, c]));
    if (p.proximo) m.set(p.proximo.id, p.proximo);
    this.#f = { ...this.#f, movimentos: { mais: false, cursor: null, ...this.#f.movimentos, eventos: [...(this.#f.movimentos?.eventos ?? []).filter((e) => !(e.tipo === 'horario' && m.has(e.id))), ...dosHorarios([...m.values()], dia, (t) => agenda.nomeTipo(t))] } };
  }
  /** Cada parte chega quando chega. Uma que falha não esconde as outras. */
  async #traz(quais: NomeFonte[]): Promise<void> {
    const r = await Promise.allSettled(quais.map((q) => this.#busca[q](null)));
    this.erro = r.some((x) => x.status === 'rejected') ? 'Uma parte da história não veio.' : '';
    this.prontas++;
  }
  /** O que quem está no balcão pode ver sem abrir o prontuário. */
  async fora(): Promise<void> {
    const le = sessao.pode('VerProntuario');
    await this.#traz([
      'movimentos',
      ...(sessao.pode('VerDocumentos') && !le ? (['documentos'] as const) : []),
      ...(sessao.pode('VenderPacote') ? (['orcamentos'] as const) : []),
      ...(le ? [] : (['arquivos'] as const)),
    ]);
    if (this.aberto) await this.#traz(this.#dentro());
  }
  /** Chegou exame ou arquivo. A linha não é lida de novo: cada leitura dela fica no histórico. */
  async refaz(): Promise<void> {
    await this.#traz(this.aberto ? ['exames', 'arquivos'] : ['arquivos']);
  }
  #dentro(): NomeFonte[] {
    return ['linha', 'exames', 'arquivos', ...(sessao.tem('infusao') ? (['infusoes'] as const) : []), ...(sessao.pode('VerDocumentos') ? (['documentos'] as const) : [])];
  }
  async abre(): Promise<void> {
    if (this.aberto || this.abrindo) return;
    this.abrindo = true;
    try {
      // As alergias primeiro: se elas não vierem, o prontuário não abre pela metade.
      await Promise.all([this.buscaAlergias(), this.#busca.linha(null)]);
      this.aberto = true;
      void this.#traz(this.#dentro().filter((x) => x !== 'linha'));
    } finally {
      this.abrindo = false;
    }
  }
  readonly buscaAlergias = async (): Promise<void> => {
    const a = await le<AlergiasDele>(`/pacientes/${this.id}/alergias`);
    this.escritas = a.escritas ?? [];
    this.negada = a.negada_no_texto ?? null;
    this.alergias = a.itens;
    this.perguntada = a.perguntada ?? null;
    this.leuAlergias = 'sim';
  };
  readonly mostraAlergias = (): Promise<void> => this.buscaAlergias().catch(() => void (this.leuAlergias ||= 'falhou'));
  async maisAntigos(): Promise<void> {
    const l = Object.entries(this.#f).filter(([, f]) => f.mais);
    await Promise.all(l.map(([n, f]) => this.#busca[n as NomeFonte](f.cursor)));
  }
}

const POR_PERTO = 8;
const perto = new Map<Id, Historia>();
/** As últimas fichas ficam à mão: ir e voltar entre duas pessoas não espera a rede. Sair do sistema recarrega a página e apaga. */
export function historiaDe(id: Id): Historia {
  const h = perto.get(id) ?? new Historia(id);
  perto.delete(id);
  perto.set(id, h);
  if (perto.size > POR_PERTO) perto.delete(perto.keys().next().value!);
  return h;
}
