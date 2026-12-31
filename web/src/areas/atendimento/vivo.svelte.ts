import { tick } from 'svelte';
import { le } from '../../nucleo/api';
import { sessao } from '../../nucleo/sessao.svelte';
import { diaFalado, partes as emPartes } from '../../nucleo/tempo';
import { plural } from '../../nucleo/texto';
import type { ArcadaApi, Atendimento } from '../../nucleo/tipos';
import { andamento } from '../casa/andamento';
import type { Programa } from '../casa/regra';
import type { Contas } from '../calculos/estado.svelte';
import { escreve } from '../numero';
import type { PlanoCurto } from '../nutricao/tipos';
import type { Parte, ParteId } from '../sistemas';
import { SITUACAO, type Cirurgia } from '../cirurgia/regra';
import type { Serie } from '../fotos/regra';
import type { DoPaciente } from '../../imagens/tipos';
import type { Achado } from '../pe/regra';
import type { Achado as NoMapa } from '../mapas/regra';
import type { Prova } from '../garganta/regra';
import type { MapaGuardado } from '../relacoes/regra';
import { ate, faltaOuFaz } from '../tempo';
import type { Aplicacao, Avaliacao, Dose, Ficha, Internado, Sigilosa, Tratamento } from '../tipos';
import { proximaDose } from '../vacinas/regra';
import { doPlano, naVez, resumoDaFicha } from './regra';

/** O que cada parte da consulta tem agora, em duas palavras. A pessoa lê a consulta inteira sem abrir nada. */
export class Vivo {
  fichas = $state.raw<Ficha[]>([]);
  av = $state.raw<Avaliacao[] | null>(null);
  planos = $state.raw<PlanoCurto[] | null>(null);
  trat = $state.raw<Tratamento[] | null>(null);
  vac = $state.raw<Dose[] | null>(null);
  apl = $state.raw<Aplicacao[] | null>(null);
  sig = $state.raw<Sigilosa[] | null>(null);
  box = $state.raw<{ x: Internado | null; livres: string[] } | null>(null);
  boca = $state.raw<ArcadaApi | null>(null);
  casa = $state.raw<Programa[] | null>(null);
  dias = $state.raw<{ dia: string; kcal: number | null }[] | null>(null);
  cir = $state.raw<Cirurgia[] | null>(null);
  fotos = $state.raw<Serie[] | null>(null);
  pes = $state.raw<Achado[] | null>(null);
  imagens = $state.raw<DoPaciente | null>(null);
  garganta = $state.raw<{ itens: NoMapa[]; provas: Prova[] } | null>(null);
  comodos = $state.raw<NoMapa[] | null>(null);
  mapa = $state.raw<MapaGuardado | null>(null);
  receitas = $state.raw<Atendimento['receitas']>([]);
  /** Só baixa na clínica que tem as contas. */
  contas = $state.raw<Contas | null>(null);
  readonly paciente: string;
  readonly atendimento: string;
  readonly partes: Parte[];

  constructor(paciente: string, atendimento: string, partes: Parte[]) {
    this.paciente = paciente;
    this.atendimento = atendimento;
    this.partes = partes;
  }
  async #itens<T>(c: string): Promise<T[]> {
    return (await le<{ itens: T[] }>(`/pacientes/${this.paciente}/${c}`)).itens;
  }
  /** Falhou, a parte fica sem frase embaixo. Quem abre vê o erro com o botão de tentar de novo. */
  le(id: ParteId): void {
    this.#busca(id).catch(() => {});
  }
  async #busca(id: ParteId): Promise<void> {
    if (id === 'medidas' || id === 'exame' || id === 'escalas') {
      this.fichas = await (await import('../ficha/lista')).fichasDaClinica();
      this.av = await this.#itens<Avaliacao>('avaliacoes');
    } else if (id === 'plano') this.planos = await this.#itens<PlanoCurto>('planos-alimentares');
    else if (id === 'tratamento') this.trat = await this.#itens<Tratamento>('tratamentos');
    else if (id === 'vacinas') this.vac = await this.#itens<Dose>('vacinas');
    else if (id === 'mapa') this.apl = await this.#itens<Aplicacao>('aplicacoes');
    else if (id === 'sigilosa') this.sig = await this.#itens<Sigilosa>('sigilosas');
    else if (id === 'casa') this.casa = await this.#itens<Programa>('para-casa');
    else if (id === 'ontem') this.dias = await this.#itens<{ dia: string; kcal: number | null }>('recordatorios');
    else if (id === 'relacoes') this.mapa = await le<MapaGuardado>(`/pacientes/${this.paciente}/relacoes`);
    else if (id === 'cirurgia') this.cir = await this.#itens<Cirurgia>('cirurgias');
    else if (id === 'fotos') this.fotos = await this.#itens<Serie>('fotos/series');
    else if (id === 'imagens') this.imagens = await le<DoPaciente>(`/pacientes/${this.paciente}/imagens`);
    else if (id === 'calculos') {
      const { Contas } = await import('../calculos/estado.svelte');
      if (!this.contas) {
        this.contas = new Contas(this.paciente);
        // Os números que o texto já traz entram no primeiro pedido, e não num segundo logo atrás.
        await tick();
      }
      await this.contas.le();
    }
    else if (id === 'pes') this.pes = await this.#itens<Achado>('pes');
    else if (id === 'garganta') this.garganta = await le(`/pacientes/${this.paciente}/mapas/garganta`);
    else if (id === 'comodos') this.comodos = await this.#itens<NoMapa>('mapas/casa');
    else if (id === 'boca') this.boca = await le<ArcadaApi>(`/pacientes/${this.paciente}/arcada`);
    else if (id === 'internacao') {
      const r = await le<{ itens: Internado[]; boxes: string[] }>('/internacao');
      this.box = { x: r.itens.find((x) => x.paciente.id === this.paciente) ?? null, livres: r.boxes.filter((b) => !r.itens.some((x) => x.box === b)) };
    }
  }
  tudo(): void {
    // Duas partes podem ler a mesma lista: uma ida só.
    const ja = new Set<string>();
    for (const p of this.partes) {
      const k = p.fichas ? 'fichas' : p.id;
      if (!ja.has(k)) this.le(p.id);
      ja.add(k);
    }
  }
  get plano(): PlanoCurto | undefined {
    return doPlano(this.planos ?? []);
  }
  #dia(q: string): string {
    return emPartes(q, sessao.fuso).dia;
  }
  diz(p: Parte): string {
    const quando = (q: string): string => faltaOuFaz(this.#dia(q), sessao.hoje);
    if (p.fichas) {
      const a = this.av?.find((x) => p.fichas!.includes(x.ficha));
      if (!a) return this.av ? 'Nada medido ainda' : '';
      const f = this.fichas.find((x) => x.id === a.ficha);
      const antes = this.av!.find((x) => x.ficha === a.ficha && x.id !== a.id);
      const r = f ? resumoDaFicha(f, a, antes) : '';
      // Cabe em uma linha: quando o número já diz o quanto mudou, a data fica para dentro da parte.
      return r.includes(',') && /(mais|menos) \S+$/.test(r) ? r : [r, quando(a.quando)].filter(Boolean).join(', ');
    }
    if (p.id === 'plano') {
      const x = this.plano;
      return !this.planos ? '' : !x ? 'Nenhum ainda' : [x.kcal ? `${escreve(x.kcal, 0)} kcal` : '', { valendo: 'valendo', rascunho: 'rascunho', encerrado: 'encerrado', modelo: '' }[x.situacao]].filter(Boolean).join(', ');
    }
    if (p.id === 'entrega') return !this.planos ? '' : this.planos.some((x) => x.situacao === 'valendo') ? 'Compras e papel' : 'Depois do plano';
    if (p.id === 'tratamento') {
      const t = this.trat?.find((x) => x.situacao === 'andando');
      return !this.trat ? '' : t ? `${naVez(t, this.atendimento)} de ${t.total}, ${t.nome.toLowerCase()}` : 'Nenhum andando';
    }
    if (p.id === 'vacinas') {
      const x = proximaDose(this.vac ?? []);
      return !this.vac ? '' : x ? `${x.nome}, ${ate(x.proxima!, sessao.hoje).toLowerCase()}` : this.vac.length ? plural(this.vac.length, 'dose na carteira', 'doses na carteira') : 'Carteira em branco';
    }
    if (p.id === 'mapa') {
      const a = this.apl?.[0];
      return !this.apl ? '' : a ? `${a.somas.map((s) => `${escreve(s.total)} ${s.unidade}`).join(' e ') || 'Sem quantidade'}, ${quando(a.quando)}` : 'Nenhuma aplicação';
    }
    if (p.id === 'sigilosa') {
      const n = this.sig?.filter((s) => s.minha).length;
      return !this.sig ? '' : n ? plural(n, 'anotação sua', 'anotações suas') : 'Fora do prontuário';
    }
    if (p.id === 'cuidado') {
      const x = this.receitas.find((r) => r.situacao === 'rascunho') ?? this.receitas.find((r) => r.situacao === 'assinada');
      return !x ? 'Nenhuma nesta sessão' : x.situacao === 'rascunho' ? 'Falta assinar' : plural(x.itens.length, 'item assinado', 'itens assinados');
    }
    if (p.id === 'casa') {
      const x = this.casa?.find((y) => y.situacao === 'andando');
      return !this.casa ? '' : x ? andamento(x, sessao.hoje) : 'Nada passado ainda';
    }
    if (p.id === 'ontem') {
      const x = this.dias?.[0];
      return !this.dias ? '' : x ? `${x.kcal === null ? 'Sem conta' : `${escreve(x.kcal, 0)} kcal`}, ${diaFalado(x.dia, sessao.hoje)}` : 'Nenhum dia contado';
    }
    if (p.id === 'relacoes') return !this.mapa ? '' : this.mapa.pessoas.length > 1 ? plural(this.mapa.pessoas.length - 1, 'pessoa em volta', 'pessoas em volta') : 'Ninguém no mapa ainda';
    if (p.id === 'cirurgia') {
      const x = this.cir?.find((c) => c.situacao !== 'encerrada');
      return !this.cir ? '' : x ? `${x.procedimento}, ${SITUACAO[x.situacao].toLowerCase()}` : this.cir.length ? plural(this.cir.length, 'já feita', 'já feitas') : 'Nenhuma';
    }
    if (p.id === 'fotos') {
      const n = this.fotos?.reduce((t, s) => t + s.fotos.length, 0);
      return n === undefined ? '' : n ? plural(n, 'foto para comparar', 'fotos para comparar') : 'Nenhuma foto ainda';
    }
    if (p.id === 'garganta') {
      const g = this.garganta, provadas = new Set(g?.provas.map((x) => x.nivel)).size, n = g?.itens.filter((x) => x.situacao === 'aberto').length;
      return !g ? '' : provadas ? plural(provadas, 'consistência provada', 'consistências provadas') : n ? plural(n, 'achado aberto', 'achados abertos') : 'Nada marcado ainda';
    }
    if (p.id === 'comodos') {
      const n = this.comodos?.filter((x) => x.situacao === 'aberto').length;
      return n === undefined ? '' : n ? plural(n, 'risco aberto', 'riscos abertos') : this.comodos!.length ? 'Tudo resolvido' : 'Nada marcado ainda';
    }
    if (p.id === 'pes') {
      const n = this.pes?.filter((x) => x.situacao === 'aberto').length;
      return n === undefined ? '' : n ? plural(n, 'achado para cuidar', 'achados para cuidar') : this.pes!.length ? 'Tudo sarado' : 'Nada marcado ainda';
    }
    if (p.id === 'imagens') {
      const e = this.imagens?.estudos[0], n = this.imagens?.pedidos.length ?? 0;
      return !this.imagens ? '' : e && this.#dia(e.chegou_em) === sessao.hoje ? 'Chegou hoje' : n ? 'Esperando o aparelho' : e ? `${plural(this.imagens.estudos.length, 'exame', 'exames')}, ${quando(e.feito_em)}` : 'Nenhuma ainda';
    }
    if (p.id === 'calculos') return this.contas?.diz() ?? '';
    if (p.id === 'tempo') return 'Tudo numa linha';
    if (p.id === 'internacao') return !this.box ? '' : this.box.x ? `Em ${this.box.x.box}, ${quando(this.box.x.desde)}` : 'Não está internado';
    if (p.id === 'boca') return !this.boca ? '' : this.boca.plano.length ? plural(this.boca.plano.length, 'dente no plano', 'dentes no plano') : 'Sem plano ainda';
    if (p.id === 'remedios') {
      const r = this.receitas.filter((x) => x.situacao !== 'cancelada');
      return r.some((x) => x.situacao === 'rascunho') ? 'Receita sem assinar' : r.length ? 'Receita assinada' : 'Nenhuma receita hoje';
    }
    return '';
  }
  /** Pede atenção agora: a frase muda de cor, e o texto já diz por quê. */
  tarde(p: Parte): boolean {
    const x = p.id === 'vacinas' ? proximaDose(this.vac ?? []) : undefined;
    return Boolean(x && x.proxima! <= sessao.hoje) || (p.id === 'remedios' && this.receitas.some((r) => r.situacao === 'rascunho'));
  }
}
