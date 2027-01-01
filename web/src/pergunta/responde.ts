import { pal } from '../areas/palavras.svelte';
import { agenda } from '../agenda/estado.svelte';
import { busca, le } from '../nucleo/api';
import { reais } from '../nucleo/dinheiro';
import { pedidos } from '../nucleo/pedidos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { alta, diaCurto, diaFalado, horaDe, partes, somaDias } from '../nucleo/tempo';
import { plural, semAcento } from '../nucleo/texto';
import type { Compromisso, Dia, Id, Profissional, TipoAtendimento } from '../nucleo/tipos';
import type { ItemEstoque } from '../gestao/tipos';
import type { Lancamento } from '../dinheiro/tipos';
import { frase as fraseDo, TIPOS, type Retorno } from '../retorno/regra';
import { AINDA_NAO, entende, type Pedido, type Quando, type Tema } from './entende';
import type { DeQuem, Quem } from './quem';

export interface Linha { id: string; nome: string; sub: string; valor?: string; vai?: () => void; /** Tocar responde a mesma pergunta, desta pessoa. */ quem?: Quem }
export interface Resposta {
  /** O que a pessoa quer saber, numa frase. */
  frase: string;
  sub: string;
  linhas: Linha[];
  /** Quantas ficaram de fora da lista. */
  mais: number;
  /** As que ficaram de fora, quando já vieram: a lista se abre inteira ali mesmo. */
  resto?: Linha[];
  /** De onde veio, e a tela que mostra tudo. */
  fonte: string;
  abre?: () => void;
  /** Veio da ficha de alguém: aparece agora, e não fica guardada na conversa. */
  clinica?: boolean;
  /** Tem alergia ou aviso: a frase vem com o sinal de atenção. */
  cuidado?: boolean;
  /** De quem se falou: é o "ela" da próxima frase. */
  quem?: Quem;
}

interface Grade { profissionais: Profissional[]; tipos: TipoAtendimento[]; compromissos: Compromisso[] }
interface Vaga { profissional_id: Id; inicio: string }

const PEDE: Record<Tema, () => boolean> = {
  entrou: () => sessao.pode('VerFinanceiro'), saiu: () => sessao.pode('VerFinanceiro'), deve: () => sessao.pode('VerFinanceiro'),
  confirmar: () => sessao.pode('VerAgenda'), faltou: () => sessao.pode('VerAgenda'), atendidos: () => sessao.pode('VerAgenda'),
  livre: () => sessao.pode('VerAgenda'), esperando: () => sessao.pode('VerAgenda'), quem_vem: () => sessao.pode('VerAgenda'),
  acabando: () => sessao.tem('estoque'), valeu: () => sessao.pode('VerIndicadores'),
  remedio: () => sessao.pode('Prescrever') && Boolean(sessao.sistema.receita), pessoa: () => sessao.pode('VerFichaPaciente'),
};
/** Exemplos do que esta pessoa pode perguntar. */
export function exemplos(): string[] {
  const v: [Tema, string][] = [['valeu', 'A Silvea se pagou?'], ['confirmar', 'Quem falta confirmar amanhã?'], ['livre', 'Próximo horário livre'], ['entrou', 'Quanto entrou ontem?'], ['deve', 'Quem está devendo?'], ['faltou', 'Quem faltou nesta semana?'], ['acabando', 'O que está acabando?']];
  return v.filter(([t]) => PEDE[t]()).map(([, x]) => x).slice(0, 4);
}

const CABEM = 5;
const corta = (l: Linha[]): Pick<Resposta, 'linhas' | 'mais' | 'resto'> => ({ linhas: l.slice(0, CABEM), mais: Math.max(0, l.length - CABEM), ...(l.length > CABEM && { resto: l.slice(CABEM) }) });
const ficha = (id: Id) => (): void => rota.vai(`/pacientes/${id}`);
/** A agenda abre num dia. Pergunta de vários dias se responde na lista inteira: abrir o primeiro dia esconderia os outros. */
const noDia = (q: Quando): Pick<Resposta, 'abre'> => (q.de === q.ate ? { abre: naAgenda(q.de) } : {});
/** Uma pessoa pode ter vindo mais de uma vez: o número de cima conta horários, e este, gente. */
const gente = (v: Compromisso[]): string => { const n = new Set(v.map((c) => c.paciente.id)).size; return n && n < v.length ? `De ${plural(n, pal.um, pal.uns)}.` : ''; };
const naAgenda = (dia: Dia) => (): void => rota.vai(`/agenda${dia === sessao.hoje ? '' : `?dia=${dia}`}`);

async function daAgenda(p: Pedido): Promise<{ v: Compromisso[]; prof: (id: Id) => string; nota: string }> {
  // A agenda abre até 42 dias de uma vez: um mês cabe, um ano não.
  const g = await le<Grade>(`/agenda${busca({ de: p.quando.de, ate: p.quando.ate })}`);
  const dela = p.quem ? g.profissionais.filter((x) => semAcento(x.nome).split(' ').some((n) => n.startsWith(p.quem))) : [];
  const ids = new Set(dela.map((x) => x.id));
  const nomes = new Map(g.profissionais.map((x) => [x.id, x.curto]));
  return { v: g.compromissos.filter((c) => !ids.size || ids.has(c.profissional_id)).sort((a, b) => (a.inicio < b.inicio ? -1 : 1)), prof: (id) => nomes.get(id) ?? '', nota: dela.length ? ` com ${dela.map((x) => x.curto).join(' e ')}` : '' };
}
const quandoFoi = (c: Compromisso, um: boolean): string => `${um ? '' : `${diaCurto(partes(c.inicio, sessao.fuso).dia)}, `}${horaDe(c.inicio, sessao.fuso)}`;

interface Conta { quantos: number; soma: number; itens: Lancamento[] }
const conta = (de: Dia, ate: Dia, tipo: Lancamento['tipo'], situacao: Lancamento['situacao']): Promise<Conta> => le<Conta>(`/caixa/maiores${busca({ de, ate, tipo, situacao })}`);

async function caixa(p: Pedido): Promise<Resposta> {
  const entra = p.tema === 'entrou';
  const { de, ate } = p.quando;
  const [foi, falta] = await Promise.all((['confirmado', 'previsto'] as const).map((s) => conta(de, ate, entra ? 'entrada' : 'saida', s))) as [Conta, Conta];
  return {
    frase: foi.soma ? `${entra ? 'Entraram' : 'Saíram'} ${reais(foi.soma)} ${p.quando.diz}.` : `Nada ${entra ? 'entrou' : 'saiu'} ${p.quando.diz}.`,
    sub: falta.soma ? `Ainda ${entra ? 'faltam entrar' : 'faltam sair'} ${reais(falta.soma)}.` : '',
    linhas: foi.itens.map((x) => ({ id: x.id, nome: x.paciente?.nome ?? x.descricao, sub: x.paciente ? x.descricao : x.categoria, valor: reais(x.valor) })),
    mais: foi.quantos - foi.itens.length, fonte: 'Caixa', abre: () => rota.vai('/caixa'),
  };
}

const FAZ: Record<Tema, (p: Pedido, de: DeQuem | null) => Promise<Resposta>> = {
  remedio: async (p, de) => (await import('./remedio')).responde(p.remedio!, de),
  pessoa: async (p, de) => (await import('./pessoa')).responde(p.pessoa!, de),
  entrou: caixa,
  saiu: caixa,
  async deve() {
    const { quantos, soma, itens } = await conta(somaDias(sessao.hoje, -365), somaDias(sessao.hoje, -1), 'entrada', 'previsto');
    return {
      frase: quantos ? `${plural(quantos, 'conta venceu', 'contas venceram')} sem pagar: ${reais(soma)}.` : 'Ninguém está devendo.',
      sub: 'No último ano, até ontem.',
      linhas: itens.map((x) => ({ id: x.id, nome: x.paciente?.nome ?? x.convenio?.nome ?? x.descricao, sub: `venceu em ${diaCurto(x.vence_em)}`, valor: reais(x.valor), ...(x.paciente && { vai: ficha(x.paciente.id) }) })),
      mais: quantos - itens.length, fonte: 'Caixa', abre: () => rota.vai('/caixa'),
    };
  },
  async confirmar(p) {
    const { v, prof, nota } = await daAgenda(p);
    const f = v.filter((c) => c.situacao === 'marcado');
    const um = p.quando.de === p.quando.ate;
    return { frase: f.length ? `${plural(f.length, 'horário sem confirmação', 'horários sem confirmação')} ${p.quando.diz}${nota}.` : `Todo mundo confirmou ${p.quando.diz}${nota}.`, sub: gente(f), ...corta(f.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) }))), fonte: 'Agenda', ...noDia(p.quando) };
  },
  async faltou(p) {
    const { v, prof, nota } = await daAgenda(p);
    const f = v.filter((c) => c.situacao === 'faltou');
    const foram = v.filter((c) => c.situacao === 'finalizado').length;
    const um = p.quando.de === p.quando.ate;
    return { frase: f.length ? `${plural(f.length, 'falta', 'faltas')} ${p.quando.diz}${nota}.` : `Ninguém faltou ${p.quando.diz}${nota}.`, sub: [gente(f), foram ? `${plural(foram, 'atendimento foi feito', 'atendimentos foram feitos')}.` : ''].filter(Boolean).join(' '), ...corta(f.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) }))), fonte: 'Agenda', ...noDia(p.quando) };
  },
  async atendidos(p) {
    const { v, prof, nota } = await daAgenda(p);
    const f = v.filter((c) => c.situacao === 'finalizado');
    const cada = [...Map.groupBy(f, (c) => c.profissional_id)].sort((a, b) => b[1].length - a[1].length);
    return { frase: f.length ? `${plural(f.length, 'atendimento', 'atendimentos')} ${p.quando.diz}${nota}.` : `Nenhum atendimento ${p.quando.diz}${nota}.`, sub: gente(f), ...corta(cada.map(([id, x]) => ({ id, nome: prof(id), sub: '', valor: String(x.length) }))), fonte: 'Agenda', ...noDia(p.quando) };
  },
  async quem_vem(p) {
    const { v, prof, nota } = await daAgenda(p);
    const um = p.quando.de === p.quando.ate;
    if (AINDA_NAO.test(p.texto)) {
      const n = v.filter((c) => c.situacao === 'marcado' || c.situacao === 'confirmado');
      return { frase: n.length ? `${plural(n.length, 'pessoa ainda não chegou', 'pessoas ainda não chegaram')} ${p.quando.diz}${nota}.` : `Não falta chegar ninguém ${p.quando.diz}${nota}.`, sub: '', ...corta(n.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) }))), fonte: 'Agenda', ...noDia(p.quando) };
    }
    const f = v.filter((c) => c.situacao !== 'cancelado' && c.situacao !== 'faltou');
    const falta = f.filter((c) => c.situacao === 'marcado').length;
    return { frase: f.length ? `${plural(f.length, 'horário marcado', 'horários marcados')} ${p.quando.diz}${nota}.` : `Ninguém marcado ${p.quando.diz}${nota}.`, sub: falta ? `${plural(falta, 'ainda não confirmou', 'ainda não confirmaram')}.` : '', ...corta(f.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) }))), fonte: 'Agenda', ...noDia(p.quando) };
  },
  async esperando() {
    const v = agenda.doDia(sessao.hoje).filter((c) => c.situacao === 'chegou').sort((a, b) => ((a.chegou_em ?? '') < (b.chegou_em ?? '') ? -1 : 1));
    return Promise.resolve({ frase: v.length ? `${plural(v.length, `${pal.bicho ? 'animal' : 'pessoa'} espera`, `${pal.bicho ? 'animais' : 'pessoas'} esperam`)} ${pal.sozinho ? 'agora' : 'na recepção'}.` : 'Ninguém esperando agora.', sub: '', ...corta(v.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${agenda.prof(c.profissional_id)?.curto ?? ''}, às ${horaDe(c.inicio, sessao.fuso)}`, ...(c.chegou_em && { valor: `${Math.max(0, Math.round((sessao.agora - Date.parse(c.chegou_em)) / 60_000))} min` }), vai: ficha(c.paciente.id) }))), fonte: 'Agenda', abre: naAgenda(sessao.hoje) });
  },
  async livre(p) {
    const de = p.quando.de < sessao.hoje ? sessao.hoje : p.quando.de;
    const ate = p.aberto ? somaDias(de, 13) : p.quando.ate;
    const g = await le<Grade>(`/agenda${busca({ de, ate: de })}`);
    const nomes = new Map(g.tipos.map((x) => [x.id, x.nome]));
    const atendem = g.profissionais.filter((x) => x.tipos.length);
    const achei = p.quem ? atendem.filter((x) => semAcento(x.nome).split(' ').some((n) => n.startsWith(p.quem))) : [];
    /** O serviço que a pessoa falou, ou o primeiro que cada um faz. O nome mais comprido vem antes: "consulta de gastro" não é "consulta". */
    const dito = [...g.tipos].sort((a, b) => b.nome.length - a.nome.length).find((x) => p.texto.includes(semAcento(x.nome)));
    const profs = (achei.length ? achei : atendem).filter((x) => !dito || x.tipos.some((y) => y.id === dito.id)).slice(0, 4);
    // Olha além do dia pedido: se ele encheu, a resposta já traz o próximo.
    const dias = String(Math.min(42, Math.max(14, Math.round((Date.parse(ate) - Date.parse(de)) / 86_400_000) + 1)));
    const serve = (v: Vaga): boolean => { const m = partes(v.inicio, sessao.fuso).min; return !p.turno || (m >= p.turno.de && m < p.turno.ate); };
    const achou = (await Promise.all(profs.map(async (x) => {
      const tipo = dito?.id ?? x.tipos[0]!.id;
      const itens = (await le<{ itens: Vaga[] }>(`/agenda/vagas${busca({ profissional_id: x.id, tipo_id: tipo, de, dias })}`)).itens.filter(serve);
      const no = itens.filter((v) => partes(v.inicio, sessao.fuso).dia <= ate);
      return (no.length ? no : itens).slice(0, profs.length === 1 ? 20 : 3).map((v) => ({ v, x, tipo, no: no.length > 0 }));
    }))).flat().sort((a, b) => (a.v.inicio < b.v.inicio ? -1 : 1));
    const no = achou.filter((x) => x.no);
    const lista = no.length ? no : achou;
    const i = lista[0];
    const diz = (q: string): string => `${diaFalado(partes(q, sessao.fuso).dia, sessao.hoje)}, às ${horaDe(q, sessao.fuso)}`;
    // Um dia só já está na frase: a lista mostra a hora.
    const pedido = [p.aberto ? '' : p.quando.diz, p.turno?.diz ?? ''].filter(Boolean).join(' ');
    const cheio = `Nada livre ${pedido || 'nos próximos dias'}${achei.length === 1 ? ` com ${achei[0]!.curto}` : ''}.`;
    const abre = (x: (typeof achou)[number]) => (): void => { pedidos.marcar = { paciente: null, tipo_id: x.tipo, vaga: { profissional_id: x.v.profissional_id, inicio: x.v.inicio } }; rota.vai('/agenda'); };
    return {
      frase: !i ? cheio : no.length ? `${p.aberto ? 'O próximo é' : 'Tem:'} ${diz(i.v.inicio)}, com ${i.x.curto}.` : cheio,
      sub: [p.quem && !achei.length && !dito ? `Ninguém com o nome ${alta(p.quem)} na agenda, então olhei toda a equipe.` : '', !i ? '' : no.length ? 'Toque num horário para marcar.' : `O próximo é ${diz(i.v.inicio)}.`].filter(Boolean).join(' '),
      ...corta(lista.map((x) => ({ id: `${x.x.id}${x.v.inicio}`, nome: no.length && de === ate ? horaDe(x.v.inicio, sessao.fuso) : alta(diz(x.v.inicio)), sub: `${x.x.curto}, ${nomes.get(x.tipo)?.toLowerCase() ?? ''}`, vai: abre(x) }))),
      fonte: 'Agenda', abre: naAgenda(i ? partes(i.v.inicio, sessao.fuso).dia : de),
    };
  },
  async valeu(p) {
    const d = await le<Retorno>(`/retorno${busca({ de: p.quando.de, ate: p.quando.ate })}`);
    const vezes = d.mensalidade && d.total.recebido ? Math.floor(d.total.recebido / d.mensalidade) : 0;
    return {
      frase: vezes ? `A Silvea se pagou ${vezes > 1 ? `${vezes} vezes ` : ''}${p.quando.diz}.` : fraseDo(d),
      sub: d.total.recebido ? `${reais(d.total.recebido)} de ${plural(d.total.quantos, 'pessoa que voltou', 'pessoas que voltaram')} porque alguém foi atrás.` : '',
      ...corta(d.grupos.filter((g) => g.quantos).map((g) => ({ id: g.tipo, nome: TIPOS[g.tipo].t, sub: plural(g.quantos, 'pessoa', 'pessoas'), ...(g.recebido && { valor: reais(g.recebido) }) }))),
      fonte: 'Retorno', abre: () => rota.vai('/retorno'),
    };
  },
  async acabando() {
    const { itens } = await le<{ itens: ItemEstoque[] }>('/estoque');
    const v = itens.filter((x) => x.ativo && x.pedir).sort((a, b) => (a.falta_dias ?? 0) - (b.falta_dias ?? 0));
    return { frase: v.length ? `${plural(v.length, 'material precisa', 'materiais precisam')} de compra.` : 'Nada acabando no estoque.', sub: v.length ? 'Acabam antes de uma entrega chegar.' : '', ...corta(v.map((x) => ({ id: x.id, nome: x.nome, sub: `${x.saldo} ${x.saldo === 1 ? x.unidade : x.unidades}`, ...(x.falta_dias !== null && { valor: x.falta_dias > 0 ? `${x.falta_dias} ${x.falta_dias === 1 ? 'dia' : 'dias'}` : 'acabou' }) }))), fonte: 'Estoque', abre: () => rota.vai('/estoque') };
  },
};

/** Se dá para responder, sem ir buscar nada. A lacuna do atalho conta como um nome. */
export const sabe = (texto: string): boolean => {
  const p = entende(texto.replace(/_{2,}/g, 'fulana'), sessao.hoje);
  return Boolean(p && PEDE[p.tema]());
};
/** "Posso dar dipirona para a Nair" e "resumo do Lucas" são pergunta mesmo sem o ponto de interrogação. */
export const deAlguem = (texto: string): boolean => ['remedio', 'pessoa'].includes(entende(texto, sessao.hoje)?.tema ?? '') && sabe(texto);
/** Nulo quando a pergunta não é uma das que o sistema sabe, ou quando o cargo não vê aquilo. */
export async function responde(texto: string, de: DeQuem | null = null): Promise<Resposta | 'sem_acesso' | null> {
  const p = entende(texto, sessao.hoje);
  if (!p) return null;
  // Quem lê a ficha e não receita, como a enfermagem: a alergia é dela também. O remédio fica com quem receita.
  if (p.tema === 'remedio' && !PEDE.remedio() && ['posso', 'dose'].includes(p.remedio!.quer) && sessao.pode('VerProntuario') && PEDE.pessoa()) {
    const r = await (await import('./pessoa')).responde({ quer: 'alergia', quem: p.remedio!.quem }, de);
    return r.quem ? { ...r, sub: [r.sub, sessao.sistema.receita ? 'Se pode dar, e quanto, é com quem receita.' : 'Receita de remédio não faz parte do sistema da sua profissão.'].filter(Boolean).join(' ') } : r;
  }
  if (p.tema === 'remedio' && !PEDE.remedio()) return { frase: 'Dúvida de remédio é com quem receita.', sub: sessao.sistema.receita ? 'Deixe um recado para quem atende.' : 'Receita de remédio não faz parte do sistema da sua profissão.', linhas: [], mais: 0, fonte: '' };
  return PEDE[p.tema]() ? FAZ[p.tema](p, de) : 'sem_acesso';
}
