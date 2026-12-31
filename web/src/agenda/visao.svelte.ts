/** O que está aberto na tela da agenda, e as colunas que isso dá. */
import { sessao } from '../nucleo/sessao.svelte';
import { alta, diaDaSemana, MESES, partes, segunda, SEMANA, somaDias } from '../nucleo/tempo';
import type { Bloqueio, Compromisso, Dia, Id } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import { fechados, livres, naRegua, parado, primeiroLivre, raias, regua, sobe, type Faixa } from './grade';

export interface Coluna {
  chave: string;
  nome: string;
  sub: string;
  dia: Dia;
  profissional_id: Id | null;
  sala_id: Id | null;
  abertas: Faixa[];
  cartoes: { c: Compromisso; de: number; ate: number; raia: number; raiasTotal: number }[];
  fechados: (Faixa & { nome: string; sub: string; bloqueio: Bloqueio | null })[];
  livres: Faixa[];
}

/** A faixa de um instante a outro dentro de um dia, cortada nas bordas. */
export function faixaNoDia(inicio: string, fim: string, dia: Dia, fuso: string): Faixa | null {
  const a = partes(inicio, fuso);
  const b = partes(fim, fuso);
  if (a.dia > dia || b.dia < dia) return null;
  const f = { de: a.dia < dia ? 0 : a.min, ate: b.dia > dia ? 1440 : b.min };
  return f.ate > f.de ? f : null;
}

class Visao {
  dia = $state<Dia>('');
  modo = $state<'dia' | 'semana'>('dia');
  por = $state<'prof' | 'sala'>('prof');
  prof = $state<Id | null>(null);
  /** No celular cabe uma coluna por vez. */
  estreita = $state(false);
  coluna = $state(0);

  profId = $derived(this.prof ?? sessao.eu?.usuario.profissional_id ?? agenda.profissionais[0]?.id ?? null);
  /** Uma pessoa numa sala só dá a mesma coluna dos dois jeitos: aí não se pergunta como repartir o dia. */
  reparte = $derived(this.por === 'sala' || agenda.profissionais.length > 1 || agenda.salas.length > 1);

  #coluna(chave: string, nome: string, dia: Dia, profissional_id: Id | null, sala_id: Id | null): Coluna {
    const fuso = sessao.fuso;
    const p = agenda.prof(profissional_id);
    const abertas = p ? agenda.abertas(p.id, dia) : uniao(agenda.profissionais.flatMap((x) => agenda.abertas(x.id, dia)));
    const meus = agenda.doDia(dia).filter((c) => (p ? c.profissional_id === p.id : c.sala_id === sala_id));
    const faixas = meus.map((c) => ({ c, ...faixaNoDia(c.inicio, c.fim, dia, fuso)! })).filter((x) => x.ate > x.de);
    const r = raias(faixas.map((x) => ({ id: x.c.id, de: x.de, ate: x.ate })));
    const bloq = [...agenda.bloqueios.values()]
      .filter((b) => (!b.profissional_id && !b.sala_id) || (p ? b.profissional_id === p.id : b.sala_id === sala_id))
      .map((b) => ({ b, f: faixaNoDia(b.inicio, b.fim, dia, fuso) }))
      .filter((x): x is { b: Bloqueio; f: Faixa } => x.f !== null);
    const vagas = livres(abertas, [...faixas.filter((x) => x.c.situacao !== 'faltou'), ...bloq.map((x) => x.f)]);
    const desde = dia < sessao.hoje ? 1440 : dia === sessao.hoje ? sessao.minuto : 0;
    const primeira = primeiroLivre(vagas, 15, desde);
    return {
      chave, nome, dia, profissional_id, sala_id, abertas,
      sub: dia < sessao.hoje ? '' : primeira === null ? (abertas.length ? 'sem horário livre' : 'não atende') : `livre às ${hm(primeira)}`,
      cartoes: faixas.map((x) => ({ ...x, raia: r.get(x.c.id)!.raia, raiasTotal: r.get(x.c.id)!.de })),
      fechados: [
        ...fechados(abertas, this.regua).map((f) => ({ ...f, sub: '', bloqueio: null })),
        ...bloq.flatMap((x) => {
          const f = naRegua(x.f, this.regua);
          return f ? [{ ...f, nome: x.b.motivo, sub: 'Horário fechado', bloqueio: x.b }] : [];
        }),
      ],
      livres: vagas,
    };
  }

  dias = $derived.by(() => {
    if (this.modo === 'dia') return [this.dia];
    const s = segunda(this.dia);
    const p = agenda.prof(this.profId);
    return [0, 1, 2, 3, 4, 5, 6].map((i) => somaDias(s, i)).filter((d, i) => i < 5 || p?.expediente.some((e) => e.dia === diaDaSemana(d)) || agenda.doDia(d).some((c) => c.profissional_id === p?.id));
  });
  regua = $derived.by(() => {
    const e = agenda.profissionais.flatMap((p) => p.expediente.map((x) => ({ de: x.de_min, ate: x.ate_min })));
    const c = this.dias.flatMap((d) => agenda.doDia(d).map((x) => faixaNoDia(x.inicio, x.fim, d, sessao.fuso)).filter((f): f is Faixa => f !== null));
    return regua([...e, ...c]);
  });
  colunas = $derived.by<Coluna[]>(() => {
    if (this.modo === 'semana') {
      const p = agenda.prof(this.profId);
      return p ? this.dias.map((d) => this.#coluna(d, `${alta(SEMANA[diaDaSemana(d)]!)}, ${Number(d.slice(8))}`, d, p.id, p.sala_id)) : [];
    }
    return this.por === 'prof'
      ? agenda.profissionais.map((p) => this.#coluna(p.id, p.nome, this.dia, p.id, p.sala_id))
      : agenda.salas.map((s) => this.#coluna(s.id, s.nome, this.dia, null, s.id));
  });
  titulo = $derived.by(() => {
    if (this.modo === 'dia') return alta(`${SEMANA[diaDaSemana(this.dia)]}, ${Number(this.dia.slice(8))} de ${MESES[+this.dia.slice(5, 7) - 1]}`);
    const a = this.dias[0]!;
    const b = this.dias[this.dias.length - 1]!;
    const mes = (d: Dia): string => MESES[+d.slice(5, 7) - 1]!;
    if (mes(a) === mes(b)) return `${Number(a.slice(8))} a ${Number(b.slice(8))} de ${mes(b)}`;
    // Dois meses por extenso empurram os botões para outra linha.
    return `${Number(a.slice(8))} de ${mes(a).slice(0, 3)} a ${Number(b.slice(8))} de ${mes(b).slice(0, 3)}`;
  });
  anda(n: number): void {
    this.vai(somaDias(this.dia, this.modo === 'semana' ? n * 7 : n));
  }
  /** A tela está no dia de hoje porque é hoje, e não porque alguém escolheu esta data. */
  #segue = false;
  /** Virou o dia: quem estava em hoje continua em hoje. Quem abriu outra data fica nela. */
  acompanha(hoje: Dia): void {
    if (this.#segue && this.dia !== hoje) this.vai(hoje);
  }
  vai(d: Dia): void {
    this.dia = d;
    this.#segue = d === sessao.hoje;
    void agenda.mostra(d);
  }
}
const hm = (m: number): string => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
function uniao(f: Faixa[]): Faixa[] {
  const r: Faixa[] = [];
  for (const x of [...f].sort((a, b) => a.de - b.de)) {
    const u = r[r.length - 1];
    if (u && x.de <= u.ate) u.ate = Math.max(u.ate, x.ate);
    else r.push({ ...x });
  }
  return r;
}
export const visao = new Visao();

/** O que sobra do dia de alguém com esta sala e este aparelho livres também. Quem se vai mudar de lugar não ocupa. */
export function livresDe(prof: Id, dia: Dia, sala: Id | null, aparelho: Id | null = null, sem?: Id): Faixa[] {
  const f = sessao.fuso;
  const ocupa = [
    ...agenda.doDia(dia).filter((c) => c.id !== sem && c.versao > 0 && c.situacao !== 'faltou' && (c.profissional_id === prof || (sala && c.sala_id === sala) || (aparelho && c.equipamento_id === aparelho))),
    ...[...agenda.bloqueios.values()].filter((b) => (!b.profissional_id && !b.sala_id) || b.profissional_id === prof || (sala && b.sala_id === sala)),
  ];
  return livres(agenda.abertas(prof, dia), ocupa.flatMap((x) => faixaNoDia(x.inicio, x.fim, dia, f) ?? []));
}

/** Os horários que servem para tantos minutos: na meia hora cheia, e também logo no começo de cada buraco. */
export function opcoes(c: { livres: Faixa[] }, dur: number, desde: number): number[] {
  const r = new Set<number>();
  for (const v of c.livres) {
    const de = sobe(Math.max(v.de, desde));
    if (de + dur <= v.ate) r.add(de);
    for (let m = Math.ceil(de / 30) * 30; m + dur <= v.ate; m += 30) r.add(m);
  }
  return [...r].sort((a, b) => a - b);
}
export const comecou = (c: Compromisso): boolean => c.situacao === 'atendimento' || parado(c.situacao);
