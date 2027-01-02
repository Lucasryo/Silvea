import { untrack } from 'svelte';
import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import { pal } from '../areas/palavras.svelte';
import { ehErro, ErroApi, le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import { diaDaSemana, diaFalado, horaDe, partes, segunda, SEMANA, somaDias } from '../nucleo/tempo';
import { primeiro } from '../nucleo/texto';
import type { Tudo } from '../salas/catalogo';
import type { AgendaResposta, Bloqueio, Compromisso, Dia, Espera, Id, Lista, Profissional, Sala, Situacao, TipoAtendimento } from '../nucleo/tipos';
import { passos } from '../desfazer/passos.svelte';
import { comum, espera, foraDoExpediente, NOME, type Faixa } from './grade';
import { Horarios } from './horarios.svelte';
import type { Troca } from './mudaConta';
import { vagas } from './vagas.svelte';

export interface Lugar { inicio: string; profissional_id: Id; sala_id: Id | null; encaixe?: boolean; acima_do_teto?: boolean }
export interface Marcacao { /** Quem pede já sabe o id, para depois achar o horário. */ id?: Id; paciente: { id: Id; nome: string }; profissional_id: Id; sala_id: Id | null; tipo_id: Id; inicio: string; duracao_min: number; encaixe: boolean; nota: string | null; espera_id: Id | null; equipamento_id?: Id | null; confirmado?: boolean; por_video?: boolean; acima_do_teto?: boolean; /** Quem paga, quando não é o da ficha. */ convenio_id?: Id | null; particular?: boolean }

/** Quando quem espera pode vir. */
export type Quando = Pick<Espera, 'preferencia' | 'dias' | 'periodos' | 'aviso_min'>;

/** A agenda na memória. O menu, a grade e os pop-outs leem daqui, e o aviso ao vivo troca só o cartão que mudou. */
class Agenda {
  readonly comps = new Horarios();
  bloqueios = new SvelteMap<Id, Bloqueio>();
  profissionais = $state.raw<Profissional[]>([]);
  salas = $state.raw<Sala[]>([]);
  tipos = $state.raw<TipoAtendimento[]>([]);
  equipamentos = $state.raw<Sala[]>([]);
  /** Motivos e preparo: só quem abre um horário precisa, e só então busca. */
  catalogo = $state.raw<Tudo | null>(null);
  espera = $state.raw<Espera[]>([]);
  /** O horário da clínica por dia da semana. Nulo não limita. */
  aberto = $state.raw<NonNullable<AgendaResposta['aberto']> | null>(null);
  carregando = $state(false);
  pronta = $state(false);
  erro = $state('');
  /** Quem acabou de faltar: é a hora de oferecer outro horário. */
  faltou = $state.raw<Compromisso | null>(null);
  /** Quem chegou desde que esta página abriu. */
  chegadas = $state.raw<{ id: Id; nome: string; quando: string }[]>([]);
  #semanas = new Map<Dia, { v: string; /** O que veio na última leitura. */ ids?: Set<Id> }>();
  /** As que estão vindo: quem pede a mesma semana espera a resposta dela. */
  #vindo = new Map<Dia, Promise<void>>();
  /** As semanas que já estão na memória. */
  readonly lidas = new SvelteSet<Dia>();
  #vista = $state<Dia>('');
  /** A segunda-feira da semana que está na tela da agenda. */
  get vista(): Dia {
    return this.#vista;
  }
  #fila = new Map<Id, Promise<unknown>>();
  #solta: (() => void)[] = [];
  /** O que a tela mostrou antes de o servidor responder: não serve para saber onde o cartão estava. */
  #palpites = new WeakSet<Compromisso>();

  liga(): void {
    if (this.#solta.length) return;
    this.#solta = [
      aoVivo.ouve('compromisso', (d) => {
        const c = d as Compromisso;
        const ja = this.comps.get(c.id);
        this.aplica(c, true);
        vagas.mexeu(ja && !this.#palpites.has(ja) ? ja : undefined, c);
      }),
      aoVivo.ouve('espera', () => void this.buscaEspera()),
      aoVivo.ouve('recarregue', () => void this.recarrega()),
      // Com o fio ligado, o servidor avisa o que voltou. Sem ele, a tela busca sozinha.
      passos.aoVoltar(() => void (sessao.ligado || this.recarrega())),
    ];
    void this.mostra(sessao.hoje);
    void this.buscaEspera();
  }
  desliga(): void {
    for (const f of this.#solta) f();
    this.#solta = [];
  }

  async mostra(dia: Dia): Promise<void> {
    const s = (this.#vista = segunda(dia));
    if (!this.#semanas.has(s)) await this.#busca(s);
  }
  /** Traz a semana deste dia para a memória, sem mudar a que está na tela. */
  async traz(dia: Dia): Promise<void> {
    if (dia && !this.#semanas.has(segunda(dia))) await this.#busca(segunda(dia));
  }
  leu(dia: Dia): boolean {
    return this.lidas.has(segunda(dia));
  }
  async buscaCatalogo(): Promise<void> {
    if (!this.catalogo) this.catalogo = await le<Tudo>('/agenda/catalogo').catch(() => null);
  }
  async recarrega(): Promise<void> {
    this.catalogo = null;
    // Algo mudou, e a resposta que ainda vinha pode ser de antes: pergunta de novo.
    this.#vindo.clear();
    // A semana aberta e a de hoje. As outras são buscadas de novo quando alguém abrir.
    const fica = new Set([this.#vista, segunda(sessao.hoje)]);
    for (const s of this.#semanas.keys()) if (!fica.has(s)) {
      this.#semanas.delete(s);
      this.lidas.delete(s);
    }
    await Promise.all([...[...fica].filter(Boolean).map((s) => this.#busca(s)), this.buscaEspera()]);
  }
  #busca(sem: Dia): Promise<void> {
    const ja = this.#vindo.get(sem);
    if (ja) return ja;
    const vez = this.#le(sem).finally(() => this.#vindo.get(sem) === vez && this.#vindo.delete(sem));
    this.#vindo.set(sem, vez);
    return vez;
  }
  async #le(sem: Dia): Promise<void> {
    // O que chegou pelo aviso enquanto a resposta vinha não está nela, e não sai por isso.
    const tinha = untrack(() => new Set([...this.#daSemana(sem).map((c) => c.id), ...this.bloqueios.keys()]));
    const etiqueta: { v: string; ids?: Set<Id> } = { v: '', ...this.#semanas.get(sem) };
    this.carregando = true;
    try {
      const r = await le<AgendaResposta | undefined>(`/agenda?de=${sem}&ate=${somaDias(sem, 6)}`, { etiqueta });
      // Algo mudou depois do pedido, e ninguém pediu esta semana de novo: a resposta é de antes.
      if (!this.#vindo.has(sem)) return await this.#busca(sem);
      this.#semanas.set(sem, etiqueta);
      this.erro = '';
      // Marcado e desfeito, o dia volta a ser igual ao que esta tela já tinha lido: o que nasceu no meio sai do mesmo jeito.
      if (!r) return this.#sobra(sem, etiqueta.ids, tinha);
      sessao.acerta(r.agora);
      // Na ordem que a clínica escolheu: o primeiro é o que vem marcado.
      const ordem = new Map(r.tipos.map((t, i) => [t.id, i]));
      this.profissionais = r.profissionais.map((p) => ({ ...p, tipos: [...p.tipos].sort((a, b) => (ordem.get(a.id) ?? 99) - (ordem.get(b.id) ?? 99)) }));
      this.salas = r.salas;
      this.tipos = r.tipos;
      this.equipamentos = r.equipamentos ?? [];
      this.aberto = r.aberto ?? null;
      this.#sobra(sem, (etiqueta.ids = new Set([...r.compromissos, ...r.bloqueios].map((x) => x.id))), tinha);
      for (const c of r.compromissos) this.aplica(c);
      for (const b of r.bloqueios) this.bloqueios.set(b.id, b);
      this.lidas.add(sem);
      this.pronta = true;
      // O que saiu de uso não vem na agenda, mas o horário já marcado continua com nome.
      if (r.compromissos.some((c) => !r.tipos.some((t) => t.id === c.tipo_id) || (c.sala_id && !r.salas.some((s) => s.id === c.sala_id)))) void this.buscaCatalogo();
    } catch (e) {
      if (!ehErro(e, 'sem_sessao')) this.erro = recado(e);
    } finally {
      this.carregando = false;
    }
  }
  #daSemana(sem: Dia): Compromisso[] {
    return [0, 1, 2, 3, 4, 5, 6].flatMap((i) => this.comps.doDia(somaDias(sem, i)));
  }
  /** Tira da memória o que já estava nesta semana e o servidor não tem mais. */
  #sobra(sem: Dia, veio: Set<Id> | undefined, tinha: Set<Id>): void {
    if (!veio) return;
    const dentro = (inicio: string): boolean => segunda(partes(inicio, sessao.fuso).dia) === sem;
    for (const c of this.#daSemana(sem)) if (c.versao > 0 && tinha.has(c.id) && !veio.has(c.id)) this.comps.delete(c.id);
    for (const [id, b] of this.bloqueios) if (tinha.has(id) && !veio.has(id) && dentro(b.inicio)) this.bloqueios.delete(id);
    if (this.faltou && !this.comps.has(this.faltou.id)) this.faltou = null;
  }
  async buscaEspera(): Promise<void> {
    try {
      this.espera = (await le<Lista<Espera>>('/agenda/espera')).itens;
    } catch {
      /* a lista de espera não pode derrubar a agenda */
    }
  }

  /** Os que a última mudança deixou com a mesma pessoa, o mesmo profissional e a mesma hora. */
  #parados = new WeakSet<Compromisso>();
  /** Este aviso deixou o horário onde estava? Sem saber como ele estava um passo antes, a resposta é não. */
  parado(c: Compromisso): boolean {
    return this.#parados.has(c);
  }
  /** Só entra o que é mais novo do que já está na tela. */
  aplica(c: Compromisso, aoVivoMesmo = false): void {
    const ja = this.comps.get(c.id);
    if (ja && ja.versao >= c.versao) return;
    // Palpite de quem mexeu aqui não conta: já está no lugar novo, e o horário pareceria não ter saído dele.
    if (ja && !this.#palpites.has(ja) && ja.versao + 1 === c.versao && ja.paciente.id === c.paciente.id && ja.profissional_id === c.profissional_id && ja.inicio === c.inicio) this.#parados.add(c);
    this.comps.set(c.id, c);
    // A falta voltou atrás: não há mais o que oferecer a quem não veio.
    if (this.faltou?.id === c.id && c.situacao !== 'faltou') this.faltou = null;
    if (aoVivoMesmo && c.atraso_min && c.atraso_min !== ja?.atraso_min && espera(c)) avisos.mostra(`${primeiro(c.paciente.nome)} avisou: atrasa ${c.atraso_min} min.`);
    if (aoVivoMesmo && c.situacao === 'cancelado' && ja && ja.situacao !== 'cancelado' && c.pelo_celular) {
      avisos.mostra(`${c.paciente.nome} desmarcou pelo celular: ${this.onde(c)}.`);
      this.#abriu(c, true);
    }
    if (aoVivoMesmo && !ja && c.versao === 1 && c.marcou_sozinho) avisos.mostra(`${c.paciente.nome} marcou pelo celular: ${this.onde(c)}.`);
    if (aoVivoMesmo && c.situacao === 'confirmado' && ja && ja.situacao !== 'confirmado' && c.pelo_celular) avisos.mostra(`${c.paciente.nome} confirmou pelo celular: ${this.onde(c)}.`);
    if (aoVivoMesmo && c.situacao === 'chegou' && ja?.situacao !== 'chegou') {
      this.chegadas = [{ id: c.id, nome: c.paciente.nome, quando: c.chegou_em ?? new Date().toISOString() }, ...this.chegadas.filter((x) => x.id !== c.id)].slice(0, 20);
    }
  }
  doDia(dia: Dia): Compromisso[] {
    return this.comps.doDia(dia).filter((c) => c.situacao !== 'cancelado');
  }
  prof(id: Id | null): Profissional | undefined {
    return this.profissionais.find((p) => p.id === id);
  }
  /** Quando alguém atende neste dia: o turno dele, dentro do horário da clínica. */
  abertas(id: Id | null, dia: Dia): Faixa[] {
    const d = diaDaSemana(dia);
    const faixa = (e: { de_min: number; ate_min: number }): Faixa => ({ de: e.de_min, ate: e.ate_min });
    const turno = (this.prof(id)?.expediente ?? []).filter((e) => e.dia === d).map(faixa);
    return this.aberto ? comum(turno, this.aberto.filter((e) => e.dia === d).map(faixa)) : turno;
  }
  /** Por que este horário fica fora do expediente, em uma frase. Vazio quando cabe. */
  fora(id: Id | null, dia: Dia, f: Faixa): string {
    const d = diaDaSemana(dia);
    return foraDoExpediente(this.abertas(id, dia), f, `${d === 0 || d === 6 ? 'no' : 'na'} ${SEMANA[d]}`);
  }
  nomeTipo(id: Id): string {
    return (this.tipos.find((t) => t.id === id) ?? this.catalogo?.tipos.find((t) => t.id === id))?.nome ?? '';
  }
  /** Quem trabalha sozinho num lugar só não ouve falar de sala. */
  get temSala(): boolean {
    return this.salas.length > (pal.sozinho ? 1 : 0);
  }
  nomeSala(id: Id | null): string {
    return (this.salas.find((s) => s.id === id) ?? this.catalogo?.salas.find((s) => s.id === id))?.nome ?? 'sem sala';
  }
  nomeAparelho(id: Id | null | undefined): string {
    return this.equipamentos.find((s) => s.id === id)?.nome ?? '';
  }
  duracaoDe(prof: Id, tipo: Id): number {
    return this.prof(prof)?.tipos.find((t) => t.id === tipo)?.duracao_min ?? this.tipos.find((t) => t.id === tipo)?.duracao_min ?? 30;
  }
  onde(c: { inicio: string; profissional_id: Id }): string {
    return `${diaFalado(partes(c.inicio, sessao.fuso).dia, sessao.hoje)} às ${horaDe(c.inicio, sessao.fuso)}, ${this.prof(c.profissional_id)?.curto ?? ''}`;
  }

  /**
   * Muda na tela na hora e confere depois. Se o servidor recusar, o cartão volta para onde estava.
   * Mudanças no mesmo cartão andam em fila: a segunda usa a versão que a primeira trouxe.
   * Resposta que se perdeu pede de novo com a mesma versão: se já tinha valido, o servidor recusa e a tela confere.
   */
  async #muda(id: Id, faz: (c: Compromisso) => Partial<Compromisso>, manda: (c: Compromisso) => Promise<Compromisso>, igual: (c: Compromisso) => boolean): Promise<boolean> {
    const vez = (this.#fila.get(id) ?? Promise.resolve()).then(async () => {
      const antes = this.comps.get(id);
      if (!antes) return false;
      const novo = { ...antes, ...faz(antes) };
      this.#palpites.add(novo);
      this.comps.set(id, novo);
      try {
        this.aplica(await manda(antes));
        return true;
      } catch (e) {
        if (this.comps.get(id) === novo) this.comps.set(id, antes);
        if (ehErro(e, 'versao_antiga', 'passo_invalido', 'nao_encontrado')) {
          const atual = await le<Compromisso>(`/agenda/compromissos/${id}`).catch(() => null);
          if (atual) {
            this.aplica(atual);
            // Um clique repetido ou a resposta que se perdeu: já está como a pessoa queria.
            if (igual(atual)) return true;
            avisos.ruim(`Outra pessoa mexeu antes. ${atual.paciente.nome} agora: ${this.onde(atual)}, ${NOME[atual.situacao].toLowerCase()}.`);
            return false;
          }
        }
        if (!ehErro(e, 'sem_sessao')) avisos.ruim(recado(e));
        return false;
      }
    });
    this.#fila.set(id, vez);
    return vez;
  }

  async passa(id: Id, para: Situacao, porque: { motivo?: string; motivo_id?: Id; /** A falta antes da hora marcada: só com a pessoa confirmando. */ antes_da_hora?: boolean } = {}): Promise<boolean> {
    const c = this.comps.get(id);
    if (!c) return false;
    const agora = new Date(sessao.agora).toISOString();
    // O servidor diz o que a pessoa pagou e continua na clínica.
    let noCaixa = '';
    const ok = await this.#muda(
      id,
      () => ({ situacao: para, ...(para === 'chegou' && !c.chegou_em && { chegou_em: agora }), ...(para === 'atendimento' && { comecou_em: agora }), ...(para === 'finalizado' && { terminou_em: agora }) }),
      async (x) => {
        const { fica, ...v } = await pede<Compromisso & { fica?: string[] }>('POST', `/agenda/compromissos/${id}/situacao`, { versao: x.versao, para, ...porque }, { repete: true });
        noCaixa = fica?.[0] ?? '';
        return v;
      },
      (x) => x.situacao === para,
    );
    if (ok) {
      const texto = { marcado: 'voltou para a confirmar', confirmado: 'confirmou', chegou: 'chegou', atendimento: 'entrou em atendimento', finalizado: 'atendimento feito', faltou: 'faltou', cancelado: 'saiu da agenda' }[para];
      avisos.mostra(`${c.paciente.nome}: ${texto}.${noCaixa && ` ${noCaixa}`}`); // O Desfazer é o do servidor: de "faltou" não se volta direto para "confirmou" por outro passo.
      if (para === 'cancelado' && c.versao > 0) this.#abriu(c);
      if (para === 'faltou' && sessao.pode('EditarAgenda') && this.comps.get(id)?.situacao === 'faltou') this.faltou = c;
    }
    return ok;
  }
  /** `junto` é a agenda inteira mudando de dia: a vaga que abre não é para oferecer a ninguém. */
  async move(id: Id, l: Lugar, junto = false): Promise<boolean> {
    const c = this.comps.get(id);
    if (!c) return false;
    const antes: Lugar = { inicio: c.inicio, profissional_id: c.profissional_id, sala_id: c.sala_id, encaixe: c.encaixe };
    const ok = await this.#leva(id, l);
    if (ok) avisos.mostra(`${c.paciente.nome} foi para ${this.onde(l)}.`, () => void this.#leva(id, antes));
    if (ok && !junto && partes(l.inicio, sessao.fuso).dia !== partes(c.inicio, sessao.fuso).dia) this.#abriu(c);
    return ok;
  }
  /** Vale para os próximos dias: a vaga de daqui a um mês se preenche sozinha. */
  #abriu(c: Compromisso, peloAviso = false): void {
    const falta = Date.parse(c.inicio) - sessao.agora;
    if (falta > 0 && falta < 8 * 86_400_000) vagas.abriu(c, peloAviso);
  }
  #leva(id: Id, l: Lugar): Promise<boolean> {
    return this.#muda(
      id,
      (x) => ({ ...l, encaixe: l.encaixe ?? x.encaixe, fim: new Date(Date.parse(l.inicio) + Date.parse(x.fim) - Date.parse(x.inicio)).toISOString() }),
      (x) => pede<Compromisso>('PATCH', `/agenda/compromissos/${id}`, { versao: x.versao, ...l }, { repete: true }),
      (x) => Date.parse(x.inicio) === Date.parse(l.inicio) && x.profissional_id === l.profissional_id,
    );
  }
  /** Serviço, sala, aparelho e quem paga, sem mudar a hora. O Desfazer vem do passo do servidor. */
  async ajusta(id: Id, m: Troca, diz: string, leu: { conferido?: boolean; guia?: 'refaz' | 'fica' } = {}): Promise<boolean> {
    const igual = (x: Compromisso): boolean => Object.entries(m).every(([k, v]) => (x[k as keyof Compromisso] ?? (typeof v === 'boolean' ? false : null)) === v);
    const ok = await this.#muda(id, () => m, (x) => pede<Compromisso>('PATCH', `/agenda/compromissos/${id}`, { versao: x.versao, ...m, ...leu }, { repete: true }), igual);
    if (ok) avisos.mostra(diz);
    return ok;
  }
  async anota(id: Id, nota: string | null): Promise<boolean> {
    return this.#muda(id, () => ({ nota }), (x) => pede<Compromisso>('PATCH', `/agenda/compromissos/${id}`, { versao: x.versao, nota }, { repete: true }), (x) => x.nota === nota);
  }

  async marca(m: Marcacao): Promise<ErroApi | null> {
    const { paciente, id = uuid7(), ...resto } = m;
    const vez: Compromisso = {
      id, paciente, profissional_id: m.profissional_id, sala_id: m.sala_id, tipo_id: m.tipo_id, inicio: m.inicio, fim: new Date(Date.parse(m.inicio) + m.duracao_min * 60_000).toISOString(),
      situacao: m.confirmado ? 'confirmado' : 'marcado', encaixe: m.encaixe, nota: m.nota, chegou_em: null, comecou_em: null, terminou_em: null, versao: 0,
    };
    // O mesmo pedido pela segunda vez: o que já está na tela fica até o servidor responder.
    this.#palpites.add(vez);
    if (!this.comps.has(id)) this.comps.set(id, vez);
    const envia = { id, paciente_id: paciente.id, ...resto };
    try {
      const feito = await pede<Compromisso>('POST', '/agenda/compromissos', envia, { repete: true });
      this.aplica(feito);
      if (m.espera_id) this.espera = this.espera.filter((e) => e.id !== m.espera_id);
      // O Desfazer é o do servidor: ele tira o horário e devolve à lista de espera quem veio de lá.
      avisos.mostra(`Marcado: ${paciente.nome}, ${this.onde(feito)}.`);
      return null;
    } catch (e) {
      if (this.comps.get(id) === vez) this.comps.delete(id);
      return e instanceof ErroApi ? e : new ErroApi(0, 'interno', recado(e));
    }
  }

  /** Vários horários da mesma pessoa de uma vez. Ou entram todos, ou nenhum. */
  async marcaSerie(m: Omit<Marcacao, 'inicio' | 'encaixe' | 'confirmado'> & { /** O serviço da segunda vez em diante. */ depois_tipo_id?: Id }, inicios: string[], fala: string): Promise<ErroApi | null> {
    const { paciente, espera_id, id = uuid7(), ...resto } = m;
    try {
      const r = await pede<{ itens: Compromisso[] }>('POST', '/agenda/series', { id, paciente_id: paciente.id, ...resto, ...(espera_id && { espera_id }), inicios }, { repete: true });
      r.itens.forEach((c) => this.aplica(c));
      if (espera_id) this.espera = this.espera.filter((e) => e.id !== espera_id);
      avisos.mostra(`${paciente.nome}: ${inicios.length} horários marcados, ${fala}.`);
      return null;
    } catch (e) {
      return e instanceof ErroApi ? e : new ErroApi(0, 'interno', recado(e));
    }
  }

  /** Os horários de uma série, os que já passaram também. */
  async serie(id: Id): Promise<Compromisso[]> {
    const { itens } = await le<{ itens: Compromisso[] }>(`/agenda/series/${id}`);
    itens.forEach((c) => this.aplica(c));
    return itens;
  }
  async mudaSerie(id: Id, m: { a_partir: Id; versao: number; inicio: string; profissional_id: Id; sala_id: Id | null; trocas: { id: Id; inicio: string }[] }, diz: string): Promise<ErroApi | null> {
    try {
      const { itens } = await pede<{ itens: Compromisso[] }>('PATCH', `/agenda/series/${id}`, m);
      itens.forEach((c) => this.aplica(c));
      avisos.mostra(diz);
      return null;
    } catch (e) {
      return e instanceof ErroApi ? e : new ErroApi(0, 'interno', recado(e));
    }
  }
  /** Sem `a_partir`, todos os que ainda não aconteceram. */
  async cancelaSerie(c: Compromisso, a_partir: Id | undefined, porque: { motivo?: string; motivo_id?: Id }): Promise<void> {
    try {
      const antes = new Map([...this.comps].filter(([, x]) => x.serie_id === c.serie_id).map(([k, x]) => [k, x.situacao]));
      const { itens } = await pede<{ itens: Compromisso[] }>('POST', `/agenda/series/${c.serie_id}/cancelar`, { ...(a_partir && { a_partir }), ...porque });
      itens.forEach((x) => this.aplica(x));
      const n = itens.filter((x) => x.situacao === 'cancelado' && antes.get(x.id) !== 'cancelado').length;
      avisos.mostra(`${c.paciente.nome}: ${n > 1 ? `${n} horários saíram` : 'a série saiu'} da agenda.`);
      this.#abriu(c);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }

  async fechaHorario({ id = uuid7(), ...b }: Omit<Bloqueio, 'id'> & { id?: Id; manter?: boolean }): Promise<ErroApi | null> {
    try {
      const r = await pede<Bloqueio>('POST', '/agenda/bloqueios', { id, ...b }, { repete: true });
      this.bloqueios.set(id, r);
      avisos.mostra(`Horário fechado: ${b.motivo}.`, () => void this.abreHorario(id));
      return null;
    } catch (e) {
      return e instanceof ErroApi ? e : new ErroApi(0, 'interno', recado(e));
    }
  }
  async abreHorario(id: Id): Promise<void> {
    const b = this.bloqueios.get(id);
    if (!b) return;
    this.bloqueios.delete(id);
    try {
      await pede('DELETE', `/agenda/bloqueios/${id}`, undefined, { repete: true });
      const { id: _, ...resto } = b;
      avisos.mostra('Horário aberto de novo.', () => void this.fechaHorario({ ...resto, manter: true }));
    } catch (e) {
      if (!ehErro(e, 'nao_encontrado')) {
        this.bloqueios.set(id, b);
        avisos.ruim(recado(e));
      }
    }
  }

  async poeNaEspera(e: { id?: Id; paciente: { id: Id; nome: string }; profissional_id: Id | null; tipo_id: Id } & Quando): Promise<ErroApi | null> {
    const { paciente, id = uuid7(), ...resto } = e;
    try {
      const r = await pede<Espera>('POST', '/agenda/espera', { id, paciente_id: paciente.id, ...resto }, { repete: true });
      this.espera = [...this.espera.filter((x) => x.id !== r.id), r];
      avisos.mostra(`${paciente.nome} entrou na lista de espera.`, () => void this.tiraDaEspera(r, false));
      return null;
    } catch (x) {
      return x instanceof ErroApi ? x : new ErroApi(0, 'interno', recado(x));
    }
  }
  /** Vai tudo junto: o que não veio fica sem preferência. */
  async mudaEspera(e: Espera, m: Quando & { profissional_id: Id | null }): Promise<ErroApi | null> {
    try {
      const r = await pede<Espera>('PATCH', `/agenda/espera/${e.id}`, { versao: e.versao, ...m });
      this.espera = this.espera.map((x) => (x.id === r.id ? r : x));
      avisos.mostra(`${e.paciente.nome}: espera atualizada.`);
      return null;
    } catch (x) {
      if (ehErro(x, 'versao_antiga')) void this.buscaEspera();
      return x instanceof ErroApi ? x : new ErroApi(0, 'interno', recado(x));
    }
  }
  async tiraDaEspera(e: Espera, avisa = true): Promise<void> {
    const antes = this.espera;
    this.espera = antes.filter((x) => x.id !== e.id);
    try {
      await pede('DELETE', `/agenda/espera/${e.id}`, undefined, { repete: true });
      if (avisa) avisos.mostra(`${e.paciente.nome} saiu da lista de espera.`, () => void this.poeNaEspera(e));
    } catch (x) {
      if (ehErro(x, 'nao_encontrado')) return;
      this.espera = antes;
      avisos.ruim(recado(x));
    }
  }
}
export const agenda = new Agenda();
