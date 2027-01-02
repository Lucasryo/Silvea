import { pal } from '../areas/palavras.svelte';
import { agenda } from '../agenda/estado.svelte';
import { busca, le } from '../nucleo/api';
import { reais } from '../nucleo/dinheiro';
import { pedidos } from '../nucleo/pedidos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { alta, diaCurto, diaDaSemana, horaDe, MESES, partes, SEMANA, somaDias } from '../nucleo/tempo';
import { plural, semAcento } from '../nucleo/texto';
import type { Compromisso, Dia, Id, Profissional, TipoAtendimento } from '../nucleo/tipos';
import type { ItemEstoque } from '../gestao/tipos';
import type { Lancamento } from '../dinheiro/tipos';
import { frase as fraseDo, TIPOS, type Retorno } from '../retorno/regra';
import { AINDA_NAO, entende, NAO_SEPARA, type Pedido, type Quando, type Tema } from './entende';
import type { DeQuem, Quem } from './quem';
import { PEDE } from './sabe';

export { deAlguem, exemplos, sabe } from './sabe';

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
  /** A pergunta vizinha que a Silvea sabe responder, para tocar. Só quando não soube a que foi feita. */
  sugere?: string[];
}
/** O nome que não é de ninguém que atende aqui: a conta seria de outra gente. */
class SemNome extends Error {}

interface Grade { profissionais: Profissional[]; tipos: TipoAtendimento[]; compromissos: Compromisso[] }
interface Vaga { profissional_id: Id; inicio: string }

const CABEM = 5;
const corta = (l: Linha[]): Pick<Resposta, 'linhas' | 'mais' | 'resto'> => ({ linhas: l.slice(0, CABEM), mais: Math.max(0, l.length - CABEM), ...(l.length > CABEM && { resto: l.slice(CABEM) }) });
const ficha = (id: Id) => (): void => rota.vai(`/pacientes/${id}`);
/** A agenda abre num dia. Pergunta de vários dias se responde na lista inteira: abrir o primeiro dia esconderia os outros. */
const noDia = (q: Quando): Pick<Resposta, 'abre'> => (q.de === q.ate ? { abre: naAgenda(q.de) } : {});
/** Uma pessoa pode ter vindo mais de uma vez: o número de cima conta horários, e este, gente. */
const gente = (v: Compromisso[]): string => { const n = new Set(v.map((c) => c.paciente.id)).size; return n && n < v.length ? `De ${plural(n, pal.um, pal.uns)}.` : ''; };
const naAgenda = (dia: Dia) => (): void => rota.vai(`/agenda${dia === sessao.hoje ? '' : `?dia=${dia}`}`);

/** O dia com o nome e a data, para ninguém precisar fazer conta: "amanhã, quinta, 31/12". Em vários dias, o primeiro e o último. */
function comData({ de, ate, diz }: Quando): string {
  if (/\d\/\d/.test(diz) && !diz.startsWith('em ')) return diz;
  const d = `${SEMANA[diaDaSemana(de)]}, ${diaCurto(de)}${de.slice(0, 4) === sessao.hoje.slice(0, 4) || Math.abs(Date.parse(de) - Date.parse(sessao.hoje)) < 92 * 86_400_000 ? '' : `/${de.slice(0, 4)}`}`;
  if (de === ate) return /\d/.test(diz) || diz.startsWith(SEMANA[diaDaSemana(de)]!) ? `${[0, 6].includes(diaDaSemana(de)) ? 'no' : 'na'} ${d}` : `${diz}, ${d}`;
  return `${diz}, de ${diaCurto(de)} a ${diaCurto(ate)}`;
}
const diaDito = (d: Dia): string => comData({ de: d, ate: d, diz: d === sessao.hoje ? 'hoje' : d === somaDias(sessao.hoje, 1) ? 'amanhã' : SEMANA[diaDaSemana(d)]! }).replace(/^n[ao] /, '');

async function daAgenda(p: Pedido): Promise<{ v: Compromisso[]; prof: (id: Id) => string; nota: string; olhei: string }> {
  // A agenda abre até 42 dias de uma vez: um mês cabe, um ano não.
  const g = await le<Grade>(`/agenda${busca({ de: p.quando.de, ate: p.quando.ate })}`);
  const dela = p.quem ? g.profissionais.filter((x) => semAcento(x.nome).split(' ').some((n) => n.startsWith(p.quem))) : [];
  const meu = p.eu ? sessao.eu?.usuario.profissional_id : null;
  const ids = new Set(meu ? [meu] : dela.map((x) => x.id));
  const nomes = new Map(g.profissionais.map((x) => [x.id, x.curto]));
  const noTurno = (c: Compromisso): boolean => { const m = partes(c.inicio, sessao.fuso).min; return !p.turno || (m >= p.turno.de && m < p.turno.ate); };
  if (p.quem && !dela.length) throw new SemNome();
  const olhei = p.eu && !meu ? 'Você não tem agenda própria, então olhei toda a equipe.' : '';
  return { olhei, v: g.compromissos.filter((c) => (!ids.size || ids.has(c.profissional_id)) && noTurno(c)).sort((a, b) => (a.inicio < b.inicio ? -1 : 1)), prof: (id) => nomes.get(id) ?? '', nota: `${p.turno ? `, ${p.turno.diz}` : ''}${meu ? ', na sua agenda' : dela.length ? `, com ${dela.map((x) => x.curto).join(' e ')}` : ''}` };
}
const quandoFoi = (c: Compromisso, um: boolean): string => `${um ? '' : `${SEMANA[diaDaSemana(partes(c.inicio, sessao.fuso).dia)]}, ${diaCurto(partes(c.inicio, sessao.fuso).dia)}, `}${horaDe(c.inicio, sessao.fuso)}`;

interface Conta { quantos: number; soma: number; itens: Lancamento[] }
const conta = (de: Dia, ate: Dia, tipo: Lancamento['tipo'], situacao: Lancamento['situacao']): Promise<Conta> => le<Conta>(`/caixa/maiores${busca({ de, ate, tipo, situacao })}`);

/** O que já entrou e o que ainda vai entrar, sem misturar: no dia que não chegou, só existe o previsto. */
async function caixa(p: Pedido): Promise<Resposta> {
  const entra = p.tema === 'entrou';
  const { de, ate, diz } = p.quando;
  if (p.formas && entra) {
    // A soma por jeito de pagar sai das linhas do período, todas: passou da página, a conta seria de um pedaço.
    const r = await le<{ itens: Lancamento[]; cursor: Id | null }>(`/caixa${busca({ de, ate, limite: '3000' })}`);
    if (r.cursor) return naoSei(p, diz, 'São lançamentos demais para somar por jeito de pagar. Pergunte de um período menor.');
    const s = p.falta || de > sessao.hoje ? 'previsto' : 'confirmado', nome = p.formas.length > 1 ? 'no cartão' : { pix: 'de Pix', credito: 'no crédito', debito: 'no débito', dinheiro: 'em dinheiro', boleto: 'de boleto', convenio: 'de convênio', transferencia: 'de transferência' }[p.formas[0]!];
    const v = r.itens.filter((x) => x.tipo === 'entrada' && x.situacao === s && x.forma && p.formas!.includes(x.forma)).sort((a, b) => b.valor - a.valor), soma = v.reduce((t, x) => t + x.valor, 0);
    return { frase: s === 'previsto' ? (soma ? `${reais(soma)} para entrar ${nome} ${diz}.` : `Nada previsto ${nome} ${diz}.`) : soma ? `Entraram ${reais(soma)} ${nome} ${diz}.` : `Nada entrou ${nome} ${diz}.`, sub: '', ...corta(v.map((x) => ({ id: x.id, nome: x.paciente?.nome ?? x.convenio?.nome ?? x.descricao, sub: x.descricao, valor: reais(x.valor) }))), fonte: 'Caixa', abre: () => rota.vai('/caixa') };
  }
  if (p.falta) {
    const f = await conta(de, ate, 'entrada', 'previsto');
    return { frase: f.soma ? `Falta receber ${reais(f.soma)} ${diz}.` : `Nada falta receber ${diz}.`, sub: '', linhas: f.itens.map((x) => ({ id: x.id, nome: x.paciente?.nome ?? x.convenio?.nome ?? x.descricao, sub: x.descricao, valor: reais(x.valor), ...(x.paciente && { vai: ficha(x.paciente.id) }) })), mais: f.quantos - f.itens.length, fonte: 'Caixa', abre: () => rota.vai('/caixa') };
  }
  const [foi, falta] = await Promise.all((['confirmado', 'previsto'] as const).map((s) => conta(de, ate, entra ? 'entrada' : 'saida', s))) as [Conta, Conta];
  const vem = de > sessao.hoje && !foi.soma, v = vem ? falta : foi;
  return {
    frase: vem ? (falta.soma ? `${reais(falta.soma)} para ${entra ? 'entrar' : 'sair'} ${diz}.` : `Nada previsto para ${entra ? 'entrar' : 'sair'} ${diz}.`) : foi.soma ? `${entra ? 'Entraram' : 'Saíram'} ${reais(foi.soma)} ${diz}.` : `Nada ${entra ? 'entrou' : 'saiu'} ${diz}.`,
    sub: !vem && falta.soma ? `Ainda ${entra ? 'faltam entrar' : 'faltam sair'} ${reais(falta.soma)}.` : '',
    linhas: v.itens.map((x) => ({ id: x.id, nome: x.paciente?.nome ?? x.descricao, sub: x.paciente ? x.descricao : x.categoria, valor: reais(x.valor) })),
    mais: v.quantos - v.itens.length, fonte: 'Caixa', abre: () => rota.vai('/caixa'),
  };
}

const FAZ: Record<Tema, (p: Pedido, de: DeQuem | null) => Promise<Resposta>> = {
  remedio: async (p, de) => (await import('./remedio')).responde(p.remedio!, de),
  pessoa: async (p, de) => (await import('./pessoa')).responde(p.pessoa!, de, { ...p.quando, dito: !p.aberto }),
  async proximo(p) {
    const { v, prof, nota, olhei } = await daAgenda(p);
    const hoje = p.quando.de === sessao.hoje;
    // Quem já chegou passa na frente, pela hora marcada. Depois, quem ainda vem.
    const aqui = v.filter((c) => c.situacao === 'chegou'), vem = v.filter((c) => (c.situacao === 'marcado' || c.situacao === 'confirmado') && (!hoje || Date.parse(c.fim) > sessao.agora));
    const c = (hoje ? aqui[0] : undefined) ?? vem[0];
    const base = { mais: 0, fonte: 'Agenda', abre: naAgenda(p.quando.de) };
    if (!c) return { ...base, frase: `Não há mais ninguém ${p.quando.diz}${nota}.`, sub: olhei, linhas: [] };
    const nome = c.paciente.nome, chegou = c.situacao === 'chegou';
    const minha = c.profissional_id === sessao.eu?.usuario.profissional_id, chama = chegou && sessao.pode('MovimentarFila');
    return {
      ...base, quem: c.paciente,
      frase: `${hoje ? 'Agora é' : 'O primeiro é'} ${nome}, às ${horaDe(c.inicio, sessao.fuso)}, com ${prof(c.profissional_id)}.`,
      sub: [!hoje ? '' : !chegou ? 'Ainda não chegou.' : p.chama ? 'Ninguém foi chamado ainda: toque para chamar.' : 'Já está na recepção.', hoje && aqui.length > 1 ? `Mais ${plural(aqui.length - 1, 'pessoa espera', 'pessoas esperam')}.` : '', olhei].filter(Boolean).join(' '),
      linhas: [
        ...(chama ? [{ id: 'chama', nome: `Chamar ${nome}`, sub: 'a equipe e a tela da sala veem', vai: () => void import('../sala/chamadas.svelte').then((m) => m.chamadas.chama(c.id, nome)) }] : []),
        ...(hoje && minha && sessao.pode('EditarProntuario') ? [{ id: 'dia', nome: 'Abrir o meu dia', sub: 'Atender fica ao lado do nome', vai: () => rota.vai('/atendimento') }] : []),
        { id: 'ficha', nome: `Abrir a ficha de ${nome}`, sub: '', vai: ficha(c.paciente.id) },
      ],
    };
  },
  async repasse(p) {
    const mes = p.quando.de.slice(0, 7), inteiro = p.quando.de.endsWith('-01') && p.quando.ate.slice(0, 7) === mes && p.quando.ate > p.quando.de;
    const r = await le<{ fechado: unknown; itens: { profissional: { id: Id; nome: string; curto: string }; a_receber: number; linhas: number }[] }>(`/repasses?mes=${mes}`);
    const meu = p.eu || !sessao.pode('VerFinanceiro') ? sessao.eu?.usuario.profissional_id : null;
    const dela = p.quem ? r.itens.filter((x) => semAcento(x.profissional.nome).split(' ').some((n) => n.startsWith(p.quem))) : meu ? r.itens.filter((x) => x.profissional.id === meu) : r.itens;
    const diz = `em ${MESES[Number(mes.slice(5)) - 1]}`, base = { mais: 0, fonte: 'Repasses', abre: () => rota.vai('/repasses') };
    if (p.quem && !dela.length) return { ...base, frase: `${alta(p.quem)} não tem repasse ${diz}.`, sub: sessao.pode('VerFinanceiro') ? 'Confira o nome. Só aparece quem atendeu no mês.' : 'O seu acesso só mostra o seu.', linhas: [] };
    const um = dela.length === 1 ? dela[0]! : null, soma = dela.reduce((s, x) => s + x.a_receber, 0);
    return {
      ...base, frase: um ? `${meu === um.profissional.id ? 'Você tem' : `${um.profissional.curto} tem`} ${reais(um.a_receber)} para receber ${diz}.` : soma ? `${reais(soma)} de repasse para a equipe ${diz}.` : `Nenhum repasse ${diz}.`,
      sub: `${r.fechado ? 'O mês está fechado.' : 'O mês ainda está aberto, e o valor pode mudar.'}${inteiro || p.aberto ? '' : ' A conta do repasse é por mês.'}`,
      linhas: um ? [] : dela.map((x) => ({ id: x.profissional.id, nome: x.profissional.nome, sub: '', valor: reais(x.a_receber) })),
    };
  },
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
    const { v, prof, nota, olhei } = await daAgenda(p);
    const f = v.filter((c) => c.situacao === 'marcado');
    const um = p.quando.de === p.quando.ate;
    return { frase: f.length ? `${plural(f.length, 'horário sem confirmação', 'horários sem confirmação')} ${p.quando.diz}${nota}.` : v.some((c) => c.situacao !== 'cancelado') ? `Todo mundo confirmou ${p.quando.diz}${nota}.` : `Ninguém marcado ${p.quando.diz}${nota}.`, sub: [gente(f), olhei].filter(Boolean).join(' '), ...corta(f.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) }))), fonte: 'Agenda', ...noDia(p.quando) };
  },
  async faltou(p) {
    const { v, prof, nota, olhei } = await daAgenda(p);
    const f = v.filter((c) => c.situacao === (p.desmarcou ? 'cancelado' : 'faltou'));
    const foram = v.filter((c) => c.situacao === 'finalizado').length;
    const um = p.quando.de === p.quando.ate;
    return { frase: f.length ? `${p.desmarcou ? plural(f.length, 'horário desmarcado', 'horários desmarcados') : plural(f.length, 'falta', 'faltas')} ${p.quando.diz}${nota}.` : `Ninguém ${p.desmarcou ? 'desmarcou' : 'faltou'} ${p.quando.diz}${nota}.`, sub: [gente(f), foram ? `${plural(foram, 'atendimento foi feito', 'atendimentos foram feitos')}.` : '', olhei].filter(Boolean).join(' '), ...corta(f.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) }))), fonte: 'Agenda', ...noDia(p.quando) };
  },
  async atendidos(p) {
    const { v, prof, nota, olhei } = await daAgenda(p);
    const f = v.filter((c) => c.situacao === 'finalizado');
    const um = p.quando.de === p.quando.ate;
    // "Quem eu atendi" quer os nomes; "quantos atendimentos" quer a conta de cada um.
    const nomes = p.eu || /\bquem\b/.test(p.texto);
    const cada = [...Map.groupBy(f, (c) => c.profissional_id)].sort((a, b) => b[1].length - a[1].length);
    return { frase: f.length ? `${plural(f.length, 'atendimento', 'atendimentos')} ${p.quando.diz}${nota}.` : `Nenhum atendimento ${p.quando.diz}${nota}.`, sub: [gente(f), olhei].filter(Boolean).join(' '), ...corta(nomes ? f.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) })) : cada.map(([id, x]) => ({ id, nome: prof(id), sub: '', valor: String(x.length) }))), fonte: 'Agenda', ...noDia(p.quando) };
  },
  async quem_vem(p) {
    const { v, prof, nota, olhei } = await daAgenda(p);
    const um = p.quando.de === p.quando.ate;
    if (AINDA_NAO.test(p.texto)) {
      const n = v.filter((c) => c.situacao === 'marcado' || c.situacao === 'confirmado');
      return { frase: n.length ? `${plural(n.length, 'pessoa ainda não chegou', 'pessoas ainda não chegaram')} ${p.quando.diz}${nota}.` : `Não falta chegar ninguém ${p.quando.diz}${nota}.`, sub: olhei, ...corta(n.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) }))), fonte: 'Agenda', ...noDia(p.quando) };
    }
    const f = v.filter((c) => c.situacao !== 'cancelado' && c.situacao !== 'faltou');
    const falta = f.filter((c) => c.situacao === 'marcado').length;
    return { frase: f.length ? `${plural(f.length, 'horário marcado', 'horários marcados')} ${p.quando.diz}${nota}.` : `Ninguém marcado ${p.quando.diz}${nota}.`, sub: [falta ? `${plural(falta, 'ainda não confirmou', 'ainda não confirmaram')}.` : '', olhei].filter(Boolean).join(' '), ...corta(f.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${quandoFoi(c, um)}, ${prof(c.profissional_id)}`, vai: ficha(c.paciente.id) }))), fonte: 'Agenda', ...noDia(p.quando) };
  },
  async esperando(p) {
    const dela = agenda.profissionais.filter((x) => p.quem && semAcento(x.nome).split(' ').some((n) => n.startsWith(p.quem)));
    if (p.quem && !dela.length) throw new SemNome();
    const v = agenda.doDia(sessao.hoje).filter((c) => c.situacao === 'chegou' && (!p.quem || dela.some((x) => x.id === c.profissional_id))).sort((a, b) => ((a.chegou_em ?? '') < (b.chegou_em ?? '') ? -1 : 1));
    return Promise.resolve({ frase: v.length ? `${plural(v.length, `${pal.bicho ? 'animal' : 'pessoa'} espera`, `${pal.bicho ? 'animais' : 'pessoas'} esperam`)} ${pal.sozinho ? 'agora' : 'na recepção'}.` : 'Ninguém esperando agora.', sub: '', ...corta(v.map((c) => ({ id: c.id, nome: c.paciente.nome, sub: `${agenda.prof(c.profissional_id)?.curto ?? ''}, às ${horaDe(c.inicio, sessao.fuso)}`, ...(c.chegou_em && { valor: `${Math.max(0, Math.round((sessao.agora - Date.parse(c.chegou_em)) / 60_000))} min` }), vai: ficha(c.paciente.id) }))), fonte: 'Agenda', abre: naAgenda(sessao.hoje) });
  },
  async livre(p) {
    const de = p.quando.de < sessao.hoje ? sessao.hoje : p.quando.de;
    const ate = p.aberto ? somaDias(de, 13) : p.quando.ate;
    const g = await le<Grade>(`/agenda${busca({ de, ate: de })}`);
    const nomes = new Map(g.tipos.map((x) => [x.id, x.nome]));
    const atendem = g.profissionais.filter((x) => x.tipos.length);
    const achei = p.eu ? atendem.filter((x) => x.id === sessao.eu?.usuario.profissional_id) : p.quem ? atendem.filter((x) => semAcento(x.nome).split(' ').some((n) => n.startsWith(p.quem))) : [];
    if (p.quem && !achei.length && !g.tipos.some((x) => semAcento(x.nome).includes(p.quem))) throw new SemNome();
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
    const diz = (q: string): string => `${diaDito(partes(q, sessao.fuso).dia)}, às ${horaDe(q, sessao.fuso)}`;
    // Um dia só já está na frase: a lista mostra a hora.
    const pedido = [p.aberto ? '' : p.quando.diz, p.turno?.diz ?? ''].filter(Boolean).join(' ');
    const cheio = `Nada livre ${pedido || 'nos próximos dias'}${achei.length === 1 ? ` com ${achei[0]!.curto}` : ''}.`;
    const abre = (x: (typeof achou)[number]) => (): void => { pedidos.marcar = { paciente: null, tipo_id: x.tipo, vaga: { profissional_id: x.v.profissional_id, inicio: x.v.inicio } }; rota.vai('/agenda'); };
    return {
      frase: !i ? cheio : no.length ? `${p.aberto ? 'O próximo' : 'Tem'}${p.turno ? ` ${p.turno.diz}` : ''}${p.aberto ? ' é' : ':'} ${diz(i.v.inicio)}, com ${i.x.curto}.` : cheio,
      sub: [p.eu && !achei.length ? 'Você não tem agenda própria, então olhei toda a equipe.' : '', !i ? '' : no.length ? 'Toque num horário para marcar.' : `O próximo é ${diz(i.v.inicio)}.`].filter(Boolean).join(' '),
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

/** A mesma pergunta sem o que não se soube separar. */
function perto(p: Pedido, diz: string, quem: string): string | null {
  const t: Partial<Record<Tema, string>> = { entrou: `Quanto entrou ${diz}`, saiu: `Quanto saiu ${diz}`, deve: 'Quem está devendo', confirmar: `Quem falta confirmar ${diz}`, faltou: `Quem faltou ${diz}`, atendidos: `Quantos atendimentos ${diz}`, quem_vem: `Quem vem ${diz}`, livre: 'Próximo horário livre', esperando: 'Quem está esperando', acabando: 'O que está acabando', valeu: 'A Silvea se pagou', proximo: 'Quem é o próximo paciente' };
  return t[p.tema] ? `${t[p.tema]}${quem ? ` com ${alta(quem)}` : ''}?` : null;
}
/** Não soube exatamente o que foi perguntado: diz isso, e não responde outra coisa no lugar. */
function naoSei(p: Pedido, diz: string, sub: string, quem = ''): Resposta {
  const x = perto(p, diz, quem);
  return { frase: 'Isto eu não sei responder com exatidão.', sub, linhas: [], mais: 0, fonte: '', ...(x && { sugere: [x] }) };
}
/** Os recursos que a clínica pode não usar: aí não é falta de acesso de ninguém. */
const MODULO: Partial<Record<Tema, [modulo: string, nome: string]>> = { acabando: ['estoque', 'O estoque'], repasse: ['repasses', 'O repasse'] };

/** Nulo quando a pergunta não é uma das que o sistema sabe, ou quando o cargo não vê aquilo. */
export async function responde(texto: string, de: DeQuem | null = null): Promise<Resposta | 'sem_acesso' | null> {
  const lido = entende(texto, sessao.hoje);
  if (!lido) return null;
  const p: Pedido = { ...lido, quando: { ...lido.quando, diz: comData(lido.quando) } };
  // Quem lê a ficha e não receita, como a enfermagem: a alergia é dela também. O remédio fica com quem receita.
  if (p.tema === 'remedio' && !PEDE.remedio() && ['posso', 'dose'].includes(p.remedio!.quer) && sessao.pode('VerProntuario') && PEDE.pessoa()) {
    const r = await (await import('./pessoa')).responde({ quer: 'alergia', quem: p.remedio!.quem }, de);
    return r.quem ? { ...r, sub: [r.sub, sessao.sistema.receita ? 'Se pode dar, e quanto, é com quem receita.' : 'Receita de remédio não faz parte do sistema da sua profissão.'].filter(Boolean).join(' ') } : r;
  }
  if (p.tema === 'remedio' && !PEDE.remedio()) return { frase: 'Dúvida de remédio é com quem receita.', sub: sessao.sistema.receita ? 'Deixe um recado para quem atende.' : 'Receita de remédio não faz parte do sistema da sua profissão.', linhas: [], mais: 0, fonte: '' };
  const m = MODULO[p.tema];
  if (m && !sessao.tem(m[0])) return { frase: `${m[1]} não está em uso nesta clínica.`, sub: 'A gerência liga em Recursos.', linhas: [], mais: 0, fonte: '' };
  // Quem atende pergunta pelo que é dele: "quanto tenho para receber" é o repasse, e não o caixa da clínica.
  if ((p.tema === 'deve' || p.tema === 'entrou') && !PEDE[p.tema]() && PEDE.repasse() && /\b(?:tenho|vou|meu|minha|eu)\b/.test(p.texto)) return FAZ.repasse({ ...p, tema: 'repasse', eu: true, aberto: true }, de);
  if (!PEDE[p.tema]()) return 'sem_acesso';
  if (p.sobrou) return naoSei(p, lido.quando.diz, `Não sei separar por "${p.sobrou}".`, NAO_SEPARA.has(p.tema) ? '' : p.quem);
  try {
    return await FAZ[p.tema](p, de);
  } catch (e) {
    if (!(e instanceof SemNome)) throw e;
    return naoSei(p, lido.quando.diz, `Ninguém com o nome ${alta(p.quem)} atende aqui.`);
  }
}
