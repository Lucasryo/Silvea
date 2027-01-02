import { agenda } from '../agenda/estado.svelte';
import { modelosDeQuemAtende } from '../atendimento/documento';
import { linhaDe } from '../atendimento/linha';
import { CATEGORIAS, FORMAS } from '../caixa/rio';
import type { Forma } from '../dinheiro/tipos';
import type { ItemEstoque, Mensagem } from '../gestao/tipos';
import { ErroApi, le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { conversas } from '../nucleo/conversas.svelte';
import { reais } from '../nucleo/dinheiro';
import { pedidos } from '../nucleo/pedidos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { alta, diaCheio, diaCurto, diaDaSemana, hora, idadeDe, instante, partes, segunda, somaDias } from '../nucleo/tempo';
import { plural, primeiro, semAcento } from '../nucleo/texto';
import type { Cargo, Compromisso, Dia, Documento, Id, Medicamento, ModeloDocumento, PacienteCurto, Receita } from '../nucleo/tipos';
import { pal } from '../areas/palavras.svelte';
import type { Balcao } from '../pix/chave';
import { fraseDe, itemDe } from '../receita/frase';
import { conhece } from '../receita/separa';
import { acha } from './acha';
import { Caso, daFrase, ENCAIXE, type Campo, type Hora, type Opcao, type Periodo, type Regra, type Remedio } from './caso.svelte';
import type { Faz, ParaQuem, Passo } from './entende';
import { ehDoPedido } from './vazias';
import { pedindo } from './estado.svelte';
import type { Mundo } from './mundo';
import { daCasa, faz as fazArea } from './especialidade';
import { dizPeriodo } from './periodo';
import { diaClaro, longe } from './quando';
import { porQueNao } from './livre';
import { buscaDe, noCatalogo } from './remedio';
import { servicosDa, type Servico } from './servico';

type Quem = { id: Id; nome: string };
const nomeDe = (p: PacienteCurto): string => p.nome_social ?? p.nome;
const vazio = (k: string, nome: string, jeito: Campo['jeito'], pede_: string, mais: Partial<Campo> = {}): Campo => ({ k, nome, jeito, v: null, t: '', de: '', precisa: true, pede: pede_, ...mais });
const dias = (n: number): string => plural(n, 'dia', 'dias');
const dizQuando = (q: Hora): string => `${diaClaro(q.dia, sessao.hoje)} às ${hora(q.min)}`;
const dizPrazo = (q: Hora): string => `${diaClaro(q.dia, sessao.hoje)}, ${hora(q.min)}`;
const horaDe = (c: { inicio: string }): Hora => partes(c.inicio, sessao.fuso);

/* ---------- quem ---------- */
/** Uma pessoa só: é ela. Mais de uma com o mesmo nome: pergunta qual, com o nascimento, e quem vem hoje na frente. */
async function quem(c: Caso, precisa = true): Promise<void> {
  const { p, m } = c;
  const aberto = m.aberto && { v: { id: m.aberto.id, nome: m.aberto.nome }, t: m.aberto.nome, de: m.aberto.de };
  const base = { k: 'quem', nome: pal.Um, jeito: 'paciente' as const, precisa };
  if (!p.quem) {
    if (aberto && (precisa || p.dela)) c.poe({ ...base, ...aberto, trecho: p.dela?.trecho });
    else if (precisa) c.poe(vazio('quem', pal.Um, 'paciente', 'Para quem?'));
    return;
  }
  const dito = p.quem;
  const hoje = agenda.doDia(m.hoje);
  const { por, certos: achou, quase } = m.pode('VerFichaPaciente') ? await acha(dito.v, { doPedido: (w) => ehDoPedido(w, m), tutor: pal.bicho }) : { por: dito.v, certos: [], quase: [] };
  const eh = (n: string): boolean => semAcento(n) === semAcento(por);
  const igual = achou.filter((x) => eh(x.nome) || eh(nomeDe(x)));
  const um = achou.length === 1 ? achou[0] : igual.length === 1 ? igual[0] : achou.find((x) => x.id === m.aberto?.id);
  if (um) {
    const nasceu = idadeDe(um, m.hoje);
    c.poe({ ...base, v: { id: um.id, nome: nomeDe(um) }, t: nomeDe(um), de: achou.length > 1 && igual.length !== 1 ? `da sua frase, ${m.aberto?.de}` : 'da sua frase', trecho: dito.trecho, confere: dito.palpite || por !== dito.v ? `Achei pelo nome${nasceu ? `, ${nasceu}` : ''}. É quem você disse?` : undefined });
    return;
  }
  const vem = (x: PacienteCurto): string => {
    const h = hoje.find((y) => y.paciente.id === x.id);
    return h ? `hoje às ${hora(horaDe(h).min)}` : '';
  };
  const opcoes = (achou.length ? achou.slice(0, 8) : quase).map((x) => ({ v: x.id, t: nomeDe(x), sub: [vem(x), x.nascimento && `nasceu em ${diaCheio(x.nascimento)}`].filter(Boolean).join(', ') })).sort((a, b) => Number(b.sub.startsWith('hoje')) - Number(a.sub.startsWith('hoje')));
  if (achou.length) c.poe(vazio('quem', pal.Um, 'paciente', `Qual ${primeiro(alta(por))}?`, { trecho: dito.trecho, opcoes, precisa: true }));
  // "A mãe da Helena": quem vem tem nome, e não é a Helena.
  else if (precisa && /^(?:mãe|mae|pai|filh|irm|espos|marido|mulher|av|ti[ao]|net)\S* de /i.test(dito.v)) c.poe(vazio('quem', pal.Um, 'paciente', `Qual é o nome ${/^(?:pai|filho|irm[aã]o|esposo|marido|avô|tio|neto)/i.test(dito.v) ? 'do' : 'da'} ${dito.v.charAt(0).toLowerCase()}${dito.v.slice(1)}?`, { trecho: dito.trecho, precisa: true }));
  // Parecido não é a pessoa: aparece para tocar, junto de criar a ficha, e nada segue enquanto ninguém escolher.
  else if (precisa) c.poe(vazio('quem', pal.Um, 'paciente', `Não achei ${alta(dito.v)}. Quem é?`, { trecho: dito.trecho, novo: [alta(por), p.fone?.v].filter(Boolean).join(', '), ...(opcoes.length && { opcoes }), precisa: true }));
  // O pedido à recepção pode ser de gente nova, sem ficha: segue, mas só depois de quem pede ver que ninguém tem esse nome.
  else if (p.vira) c.poe(vazio('quem', pal.Um, 'paciente', `Não achei ${alta(dito.v)}`, { trecho: dito.trecho, precisa: false, confere: 'Ninguém com esse nome tem ficha. Confira antes de mandar.', ...(opcoes.length && { opcoes }) }));
}
const pessoa = (c: Caso): Quem | null => c.v<Quem>('quem');
/** O atendimento de hoje com quem pede, se ele está na agenda. */
const visita = (c: Caso): Compromisso | undefined => agenda.doDia(sessao.hoje).find((y) => y.paciente.id === pessoa(c)?.id && y.profissional_id === sessao.eu?.usuario.profissional_id && (y.situacao === 'atendimento' || y.situacao === 'finalizado'));
const nomeQuem = (c: Caso): string => primeiro(pessoa(c)?.nome ?? '');

/* ---------- agenda ---------- */
let guardada: { em: number; dia: Dia; v: Promise<Compromisso[]> } | null = null;
/** O que a agenda já tem pela frente. Várias perguntas da mesma frase usam a mesma leitura. */
function pelaFrente(): Promise<Compromisso[]> {
  if (!guardada || guardada.dia !== sessao.hoje || Date.now() - guardada.em > 15_000)
    guardada = { em: Date.now(), dia: sessao.hoje, v: le<{ compromissos: Compromisso[] }>(`/agenda?de=${sessao.hoje}&ate=${somaDias(sessao.hoje, 41)}`).then((x) => x.compromissos, () => { guardada = null; return []; }) };
  return guardada.v;
}
/** O horário marcado de que a frase fala. Com mais de um, pergunta: desmarcar o errado é pior que um toque. */
async function marcado(c: Caso, so: (x: Compromisso) => boolean, dia?: Dia, hr?: number | null, dito?: string): Promise<void> {
  const q = pessoa(c);
  c.nao = '';
  if (!q) return c.tira('horario');
  const este = c.m.horario;
  if (este && este.paciente.id === q.id && so(este))
    return c.poe({ k: 'horario', nome: 'Horário de agora', jeito: 'escolha', precisa: true, v: este.id, t: `${dizQuando(horaDe(este))}, ${agenda.prof(este.profissional_id)?.curto ?? ''}`, de: 'desta conversa', trecho: dito });
  const dela = (await pelaFrente()).filter((x) => x.paciente.id === q.id && so(x) && (!dia || horaDe(x).dia === dia));
  const naHora = dela.filter((x) => horaDe(x).min === hr);
  const v = (naHora.length ? naHora : dela).sort((a, b) => a.inicio.localeCompare(b.inicio));
  const diz = (x: Compromisso): string => `${dizQuando(horaDe(x))}, ${agenda.prof(x.profissional_id)?.curto ?? ''}`;
  const base = { k: 'horario', nome: 'Horário de agora', jeito: 'escolha' as const, precisa: true };
  if (!v.length) {
    c.tira('horario');
    c.nao = `${q.nome} não tem horário marcado ${dia ? diaClaro(dia, sessao.hoje).toLowerCase() : 'daqui para a frente'}.`;
  } else if (v.length === 1) c.poe({ ...base, v: v[0]!.id, t: diz(v[0]!), de: 'da agenda', trecho: dito, confere: typeof hr === 'number' && !naHora.length ? `Você disse ${hora(hr)}, e na agenda é às ${hora(horaDe(v[0]!).min)}. É este?` : undefined });
  else c.poe(vazio('horario', 'Horário de agora', 'escolha', 'Qual dos horários?', { opcoes: v.slice(0, 6).map((x) => ({ v: x.id, t: diz(x), sub: agenda.nomeTipo(x.tipo_id) })) }));
}
/** Os que a agenda já leu de um dia que passou: a falta de ontem não está no que vem pela frente. */
const passados = new Map<Id, Compromisso>();
type Estado = 'chegou' | 'faltou' | 'confirmou';
/** Tarefa é um pedido entre vinte: o que lê o prazo e grava desce na vez dela. */
const tarefas = (): Promise<typeof import('../interno/tarefas')> => import('../interno/tarefas');
const ONDE_ESTA: Partial<Record<Compromisso['situacao'], string>> = { confirmado: 'já confirmou', chegou: 'já chegou', atendimento: 'já está em atendimento', finalizado: 'já passou pelo atendimento', faltou: 'já está com falta' };
const DE_ONDE: Record<Estado, Compromisso['situacao'][]> = { chegou: ['marcado', 'confirmado', 'faltou'], faltou: ['marcado', 'confirmado', 'chegou'], confirmou: ['marcado'] };
/** O horário de que se conta alguma coisa: o do dia dito. Sem dia, o de hoje e, na confirmação, o próximo. */
async function contado(c: Caso, faz: Estado): Promise<void> {
  const q = pessoa(c), dia = c.p.dia?.v ?? (faz === 'confirmou' ? undefined : sessao.hoje);
  c.nao = '';
  c.tira('horario');
  if (!q) return;
  if (c.p.naoServe && !c.p.dia) return void (c.nao = `${c.p.naoServe.v} Diga o dia certo.`);
  const doDia = dia && dia < sessao.hoje ? (await le<{ compromissos: Compromisso[] }>(`/agenda?de=${dia}&ate=${dia}`)).compromissos : await pelaFrente();
  for (const x of doDia) if (horaDe(x).dia < sessao.hoje) passados.set(x.id, x);
  const dela = doDia.filter((x) => x.paciente.id === q.id && x.situacao !== 'cancelado' && (!dia || horaDe(x).dia === dia)).sort((a, b) => a.inicio.localeCompare(b.inicio));
  const serve = dela.filter((x) => DE_ONDE[faz].includes(x.situacao)), naHora = serve.filter((x) => horaDe(x).min === c.p.hora?.v), v = naHora.length ? naHora : serve;
  const diz = (x: Compromisso): string => `${dizQuando(horaDe(x))}, ${agenda.prof(x.profissional_id)?.curto ?? ''}`;
  const base = { k: 'horario', nome: 'Horário', jeito: 'escolha' as const, precisa: true, trecho: c.p.dia?.trecho };
  const cedo = (x: Compromisso): string | undefined => (faz === 'faltou' && Date.parse(x.inicio) > sessao.agora ? 'Ainda não deu a hora. Marque a falta só se já souber que não vem.' : undefined);
  if (v.length === 1) c.poe({ ...base, v: v[0]!.id, t: diz(v[0]!), de: 'da agenda', confere: cedo(v[0]!) });
  else if (v.length) c.poe(vazio('horario', 'Horário', 'escolha', 'Qual dos horários?', { opcoes: v.slice(0, 6).map((x) => ({ v: x.id, t: diz(x), sub: agenda.nomeTipo(x.tipo_id) })) }));
  else c.nao = dela[0] ? `${q.nome} ${ONDE_ESTA[dela[0].situacao] ?? 'não pode mudar'}: ${diz(dela[0]).toLowerCase()}.` : `${q.nome} não tem horário ${dia ? diaClaro(dia, sessao.hoje).toLowerCase() : 'marcado daqui para a frente'}.`;
}
async function marcaEstado(c: Caso, para: 'chegou' | 'faltou' | 'confirmado'): Promise<boolean> {
  const x = await doHorario(c);
  if (!x) return false;
  agenda.aplica(x);
  guardada = null;
  c.horario = x.id;
  return agenda.passa(x.id, para, { ...(c.v<string>('motivo') && { motivo: c.v<string>('motivo')! }), ...(para === 'faltou' && Date.parse(x.inicio) > sessao.agora && { antes_da_hora: true }) });
}
const doEstado = (faz: Estado, para: 'chegou' | 'faltou' | 'confirmado', titulo: string): Regra => ({
  titulo: () => titulo,
  async junta(c) {
    await quem(c);
    await contado(c, faz);
  },
  async depois(c, k) {
    if (k === 'quem') await contado(c, faz);
  },
  aqui: (c) => marcaEstado(c, para),
  botao: () => titulo,
  diz: () => 'Dá para desfazer.',
});
const doHorario = async (c: Caso): Promise<Compromisso | undefined> => (c.m.horario && c.m.horario.id === c.v<Id>('horario') ? c.m.horario : ((await pelaFrente()).find((x) => x.id === c.v<Id>('horario')) ?? passados.get(c.v<Id>('horario') ?? '')));

interface VagaLivre { profissional_id: Id; inicio: string }
/** Com `min`, só os dias em que aquela hora cabe: as vagas em fila pulam de consulta em consulta, e às 10h pode caber sem estar nelas. */
const vagas = (prof: Id, tipo: Id, de: Dia, n: number, min?: number, menos?: Id | null): Promise<Hora[]> =>
  le<{ itens: VagaLivre[] }>(`/agenda/vagas?profissional_id=${prof}&tipo_id=${tipo}&de=${de}&dias=${n}${min === undefined ? '' : `&minuto=${min}`}${menos ? `&menos=${menos}` : ''}`).then((r) => r.itens.map(horaDe), () => []);
/** Do mesmo dia que já está na gota, basta a hora. */
const opcoesDe = (l: Hora[], dia: Dia): Opcao[] => l.slice(0, 6).map((h) => ({ v: `${h.dia}T${h.min}`, t: l.slice(0, 6).every((x) => x.dia === dia) ? hora(h.min) : dizQuando(h) }));
/** "No mesmo horário": a hora é a que ela já tem. Quem disse só a semana fica também no mesmo dia dela. */
function mesmaHora(c: Caso, x: Compromisso | undefined): void {
  const { p } = c;
  // Disse só a hora: é no dia em que ela já está.
  if (x && !p.dia && !p.naoServe && !p.mesma && (p.hora || p.turno)) p.dia = { v: horaDe(x).dia, trecho: '' };
  if (!p.mesma || !x) return;
  const era = horaDe(x), diaMesmo = p.dia && p.ate ? Array.from({ length: 7 }, (_, i) => somaDias(p.dia!.v, i)).find((d) => d <= p.ate!.v && diaDaSemana(d) === diaDaSemana(era.dia)) : undefined;
  p.hora = { v: era.min, trecho: p.mesma.trecho };
  if (diaMesmo) {
    p.dia = { ...p.dia!, v: diaMesmo };
    delete p.ate;
  }
  delete p.perto;
}
/** O dia e a hora: os da frase, se estão livres. Ocupados, pergunta: nenhum dos dois muda sem um toque. O que não foi dito vem da primeira vaga. */
async function quando(c: Caso, prof: Id | null, tipo: Id | null): Promise<void> {
  const { p, m } = c;
  const base = { k: 'quando', nome: 'Quando', jeito: 'quando' as const, precisa: true };
  const trecho = [p.dia?.trecho, p.turno?.trecho, p.hora?.trecho].filter(Boolean).join(' ') || undefined;
  if (p.naoServe && !p.dia) return c.poe(vazio('quando', 'Quando', 'quando', `${p.naoServe.v} Que dia?`, { trecho: p.naoServe.trecho }));
  const palpite = p.dia?.palpite || p.hora?.palpite;
  // "18/10" dito em dezembro: este ano já passou. A pessoa confirma o ano antes de marcar tão longe.
  const outroAno = p.dia && longe(p.dia.v, m.hoje) && !/\d{4}|\/\d+\/\d|ano que vem/.test(p.dia.trecho) ? `Este ano já passou. É em ${p.dia.v.slice(0, 4)}?` : undefined;
  if (!prof || !tipo) {
    if (p.dia && p.hora) c.poe({ ...base, v: { dia: p.dia.v, min: p.hora.v }, t: dizQuando({ dia: p.dia.v, min: p.hora.v }), de: 'da sua frase', trecho, confere: outroAno });
    else c.poe(vazio('quando', 'Quando', 'quando', p.dia || p.turno ? 'A vaga depende de quem atende' : 'Que dia e que hora?', { trecho }));
    return;
  }
  const de = p.dia?.v ?? m.hoje;
  const cabe = (h: Hora): boolean => (!p.turno || (h.min >= p.turno.v.de && h.min < p.turno.v.ate)) && (!p.hora || h.min === p.hora.v);
  // Remarcar para dali a pouco: o próprio horário não atrapalha.
  const seu = c.v<Id>('horario');
  const umDia = p.dia && !p.perto && !p.ate;
  const doDia = await vagas(prof, tipo, de, umDia ? 1 : p.ate ? Math.min(42, Math.max(1, Math.round((Date.parse(p.ate.v) - Date.parse(de)) / 86_400_000) + 1)) : 14, umDia ? undefined : p.hora?.v, seu);
  /** O que foi dito não cabe: o dia e a hora são de quem pede, e o que se oferece é para tocar. Primeiro o mesmo dia, e outro só quando ele está cheio. */
  const pergunta = async (falta: string, encaixa?: Hora): Promise<void> => {
    const alvo = p.hora?.v ?? p.turno?.v.de ?? 0;
    const noDia = doDia.length ? doDia : umDia ? [] : await vagas(prof, tipo, de, 14, undefined, seu);
    const perto = noDia.length ? [...noDia].sort((x, y) => x.dia.localeCompare(y.dia) || Math.abs(x.min - alvo) - Math.abs(y.min - alvo)).slice(0, 4).sort((x, y) => x.dia.localeCompare(y.dia) || x.min - y.min) : await vagas(prof, tipo, de, 28, undefined, seu);
    const opcoes = opcoesDe(perto, de);
    return c.poe(vazio('quando', 'Quando', 'quando', `${falta}${umDia && !doDia.length ? (encaixa ? ', e o dia está cheio' : '') : ''}. ${perto.length ? 'Qual destas?' : 'Que outra hora?'}`, { trecho, opcoes: [...opcoes, ...(encaixa && c.faz === 'marcar' && opcoes.length ? [{ v: `${encaixa.dia}T${encaixa.min}T${ENCAIXE}`, t: `${hora(encaixa.min)}, como encaixe` }] : [])] }));
  };
  if (umDia && p.dia && p.hora) {
    const v = { dia: p.dia.v, min: p.hora.v };
    const livre = Boolean(p.encaixe) || doDia.some(cabe) || (await vagas(prof, tipo, v.dia, 1, v.min, seu)).length > 0;
    const fora = livre && !p.encaixe ? '' : porQueNao(v, agenda.duracaoDe(prof, tipo), agenda.prof(prof)?.expediente, m.hoje, m.minuto);
    // Ocupada ou fechada: a hora fica por escolher. O encaixe é escolha de quem pede, nunca o caminho do Enter.
    if (!livre && !fora) return pergunta(`${dizQuando(v)} não está livre`, v);
    const perto = livre ? [] : [...doDia].sort((a, b) => Math.abs(a.min - v.min) - Math.abs(b.min - v.min)).slice(0, 4).sort((a, b) => a.min - b.min);
    c.poe({ ...base, v, t: dizQuando(v), de: 'da sua frase', trecho, mesmo: Boolean(fora), confere: fora || (outroAno ?? (palpite ? `Entendi ${hora(v.min)}. Confira.` : undefined)), opcoes: opcoesDe(perto, v.dia) });
    return;
  }
  const dito = [p.dia && diaClaro(p.dia.v, m.hoje).split(',')[0]!.toLowerCase(), p.turno?.v.diz, !umDia && p.hora && `às ${hora(p.hora.v)}`].filter(Boolean).join(' ');
  // "Retorno do João em 15 dias" diz o dia e não diz a hora: quem marca escolhe, entre as livres daquele dia.
  if (c.faz === 'marcar' && umDia && !p.hora && !p.turno && doDia.length && /\bretorno\b|\bvolt(?:a|ar)\b/.test(semAcento(p.frase))) return c.poe(vazio('quando', 'Quando', 'quando', `${diaClaro(de, m.hoje)}, a que horas?`, { trecho, opcoes: opcoesDe(doDia, de) }));
  const l = doDia.filter(cabe), v = l[0];
  if (!v) {
    if (p.dia || p.turno || p.hora) return pergunta(`Sem vaga ${umDia ? `${diaClaro(de, m.hoje).toLowerCase()}${p.turno ? ` ${p.turno.v.diz}` : ''}` : dito}`);
    return c.poe(vazio('quando', 'Quando', 'quando', 'Não achei vaga nos próximos dias. Quando pode ser?', { trecho }));
  }
  c.poe({ ...base, v, t: dizQuando(v), de: dito ? `primeira vaga, ${dito}` : 'primeira vaga', trecho, confere: outroAno, opcoes: opcoesDe(l, v.dia) });
}
/** "Põe o Igor mais cedo": não disse a hora, então as livres antes da dele, no mesmo dia, ficam para tocar. */
async function puxado(c: Caso, x: Compromisso | undefined): Promise<boolean> {
  const { puxa, dia, hora: dita, turno } = c.p;
  if (!puxa || dita || turno || !x) return false;
  const h = horaDe(x), d = dia?.v ?? h.dia, cedo = puxa.v === 'cedo';
  const l = (await vagas(c.v<Id>('prof') ?? x.profissional_id, x.tipo_id, d, 1, undefined, x.id)).filter((v) => d !== h.dia || (cedo ? v.min < h.min : v.min > h.min));
  const perto = cedo && d === h.dia ? l.slice(-6) : l;
  c.poe(vazio('quando', 'Quando', 'quando', l.length ? `${diaClaro(d, sessao.hoje)}, a que horas?` : `Não há vaga mais ${puxa.v} ${diaClaro(d, sessao.hoje).toLowerCase()}. Que outra hora?`, { trecho: puxa.trecho, opcoes: opcoesDe(perto, d) }));
  return true;
}
/** A hora que a pessoa escreveu à mão no cartão: vale, e o botão diz quando ela é fora do expediente. */
function daMao(c: Caso, prof: Id | null, tipo: Id | null): void {
  const x = c.acha('quando'), h = c.v<Hora>('quando');
  if (!x || !h || !prof || !tipo || h.encaixe) return;
  const fora = porQueNao(h, agenda.duracaoDe(prof, tipo), agenda.prof(prof)?.expediente, c.m.hoje, c.m.minuto);
  if (fora) c.poe({ ...x, mesmo: true, confere: fora, opcoes: undefined });
}
const mesmo = (c: Caso): boolean => Boolean(c.acha('quando')?.mesmo);
const encaixe = (c: Caso): boolean => Boolean(c.p.encaixe || c.v<Hora>('quando')?.encaixe);
/** "Com o Davi Souza", e aqui só há o Davi Arantes: não é ele. A pessoa escolhe quem é, ou outra. */
function qualDeles(k: string, nome: string, dito: { v: string; trecho: string }, gente: { v: Id; t: string }[]): Campo {
  const um = semAcento(primeiro(dito.v)), n = dito.v.split(' ').length;
  const mesmos = gente.filter((x) => semAcento(primeiro(x.t)) === um);
  return vazio(k, nome, 'escolha', mesmos.length > 1 && n === 1 ? `Qual ${dito.v}?` : `Não achei ${dito.v} na equipe. ${k === 'para' ? 'Para quem é?' : 'Quem é?'}`, { trecho: dito.trecho, opcoes: mesmos.length > 1 && n === 1 ? mesmos : [...mesmos, ...gente.filter((x) => !mesmos.includes(x))] });
}
/** De quem é a agenda: de quem a frase disse, de quem fala, ou de quem atendeu a pessoa da última vez. */
async function comQuem(c: Caso): Promise<void> {
  const { p, m } = c;
  const area = p.area;
  /** Os serviços de que a frase fala. Quem não faz nenhum deles não entra na conta. */
  const pede_ = p.tipo || area ? servicosDa(p.frase, agenda.tipos, p.tipo?.v, area?.v) : [];
  const fazem_ = agenda.profissionais.filter((x) => x.tipos.some((t) => pede_.some((y) => y.id === t.id)));
  const quais = fazem_.length ? fazem_ : agenda.profissionais;
  const base = { k: 'prof', nome: 'Com quem', jeito: 'escolha' as const, precisa: true, opcoes: quais.map((x) => ({ v: x.id, t: x.nome })) };
  const poe = (id: Id, mais: Pick<Campo, 'de'> & Partial<Campo>): void => c.poe({ ...base, v: id, t: agenda.prof(id)?.nome ?? '', ...mais });
  if (p.prof && agenda.prof(p.prof.v)) return poe(p.prof.v, daFrase(p.prof));
  if (p.qual) return c.poe(qualDeles('prof', 'Com quem', p.qual, agenda.profissionais.map((x) => ({ v: x.id, t: x.nome }))));
  if (area && !(agenda.profissionais.length === 1 && daCasa(area.v, sessao.areas))) {
    const fazem = agenda.profissionais.map((x) => ({ x, e: fazArea(area.v, x.especialidades ?? []) ?? pede_.find((t) => fazArea(area.v, [t.especialidade ?? '', t.nome]) && x.tipos.some((y) => y.id === t.id))?.nome ?? null })).filter((y) => y.e);
    if (fazem.length === 1) return poe(fazem[0]!.x.id, { ...daFrase(area), v: fazem[0]!.x.id, de: `faz ${fazem[0]!.e}` });
    if (fazem.length) return c.poe(vazio('prof', 'Com quem', 'escolha', `Qual ${area.v.toLowerCase()}?`, { trecho: area.trecho, opcoes: fazem.map(({ x, e }) => ({ v: x.id, t: x.nome, sub: e ?? '' })) }));
    if (!daCasa(area.v, sessao.areas)) return c.poe(vazio('prof', 'Com quem', 'escolha', `Ninguém aqui está no cadastro como ${area.v.toLowerCase()}. Com quem?`, { trecho: area.trecho, opcoes: agenda.profissionais.map((x) => ({ v: x.id, t: x.nome, sub: x.especialidades?.join(', ') ?? '' })) }));
  }
  if (agenda.profissionais.length === 1) return c.poe({ ...base, v: agenda.profissionais[0]!.id, t: agenda.profissionais[0]!.nome, de: 'só uma pessoa atende' });
  if (quais.length === 1) return poe(quais[0]!.id, { de: `faz ${pede_[0]!.nome}` });
  if (m.eu.profissional_id && quais.some((x) => x.id === m.eu.profissional_id)) return poe(m.eu.profissional_id, { de: 'a sua agenda' });
  const q = pessoa(c);
  if (q && m.pode('VerFichaPaciente')) {
    const l = await le<{ itens: { tipo: string; situacao: string | null; por: string | null }[] }>(`/pacientes/${q.id}/movimentos`).catch(() => ({ itens: [] }));
    const ultimo = quais.find((x) => x.nome === l.itens.find((i) => i.tipo === 'horario' && i.situacao === 'finalizado')?.por);
    if (ultimo) return poe(ultimo.id, { de: 'da última visita' });
  }
  c.poe(vazio('prof', 'Com quem', 'escolha', 'Com quem?', { opcoes: base.opcoes }));
}
/** O preço desce depois, e sem ele também se marca. */
let precos: typeof import('./preco') | null = null;
async function preco(c: Caso): Promise<void> {
  precos ??= await import('./preco').catch(() => null);
  await precos?.busca(pessoa(c)?.id);
}
/** Até aqui, e sem ninguém ter dito o serviço, vai o primeiro. É o mesmo limite do Marcar (`agenda/servico.ts`). */
const CABEM = 6;
/** O serviço muda o preço e o tempo: na dúvida, pergunta. Só entre poucos, e sem ninguém ter dito nada, vai o primeiro, com o aviso de que foi ele. */
function tipo(c: Caso): void {
  const id = c.v<Id>('prof') ?? '';
  const prof = agenda.prof(id || null);
  const deles: Servico[] = agenda.tipos.filter((t) => !prof || prof.tipos.some((x) => x.id === t.id));
  const opcao = (t: Servico): Opcao => ({ v: t.id, t: t.nome, sub: precos?.doServico(t.id, id, pessoa(c)?.id) ?? '' });
  const tipos = deles.map(opcao);
  const base = { k: 'tipo', nome: 'Serviço', jeito: 'escolha' as const, precisa: true, opcoes: tipos };
  const { tipo: dito, area, frase } = c.p;
  const ja = c.acha('tipo');
  if (ja?.v && tipos.some((t) => t.v === ja.v)) return c.poe({ ...ja, opcoes: tipos });
  // Procura na casa toda, e só depois no que esta pessoa faz: "consulta de cardio com o Davi" não pode virar a consulta comum dele.
  const pedidos_ = servicosDa(frase, agenda.tipos, dito?.v, area?.v);
  const da = pedidos_.length ? pedidos_.filter((t) => deles.includes(t)) : servicosDa(frase, deles, dito?.v, area?.v);
  const trecho = [dito?.trecho, area?.trecho].filter(Boolean).join(' ') || undefined;
  const semArea = area && prof && !da.some((t) => fazArea(area.v, [t.especialidade ?? '', t.nome])) && !fazArea(area.v, prof.especialidades ?? []) && !daCasa(area.v, sessao.areas);
  if (da.length === 1) return c.poe({ ...base, v: da[0]!.id, t: da[0]!.nome, de: 'da sua frase', trecho: dito?.trecho ?? area?.trecho, confere: semArea ? `Não achei ${area.v.toLowerCase()} com ${prof.curto}. É ${da[0]!.nome.toLowerCase()} mesmo?` : dito?.palpite ? 'Entendi assim. Confira.' : undefined });
  if (da.length) return c.poe(vazio('tipo', 'Serviço', 'escolha', 'Qual destes?', { trecho, opcoes: da.map(opcao) }));
  // Alguém faz, mas não esta pessoa: trocar de serviço sem dizer mudaria o preço.
  const [outro] = pedidos_;
  if (outro && prof) return c.poe(vazio('tipo', 'Serviço', 'escolha', `${prof.curto} não faz ${outro.nome}. Qual serviço?`, { trecho, opcoes: tipos }));
  // Disse a profissão numa casa de várias, e nenhum serviço tem esse nome: o primeiro da lista seria palpite no preço.
  if (!tipos[0] || tipos.length > CABEM || (area && sessao.areas.length > 1)) return c.poe(vazio('tipo', 'Serviço', 'escolha', 'Qual serviço?', { trecho, opcoes: tipos }));
  c.poe({ ...base, v: tipos[0].v, t: tipos[0].t, de: 'você não disse' });
}
const encaixa = (c: Caso, x: { codigo?: string; message: string }, faz: () => Promise<boolean>): boolean => {
  c.erro = x.message;
  c.saida = x.codigo === 'horario_ocupado' || x.codigo === 'sala_ocupada' ? { t: 'Marcar como encaixe', faz } : null;
  return false;
};
async function marca(c: Caso, encaixe: boolean): Promise<boolean> {
  const q = pessoa(c)!, h = c.v<Hora>('quando')!, prof = c.v<Id>('prof')!, t = c.v<Id>('tipo')!;
  const fixa = agenda.prof(prof)?.sala_id ?? null;
  const id = c.id('marca', q.id, prof, t, h.dia, h.min);
  const x = await agenda.marca({ id, paciente: q, profissional_id: prof, sala_id: agenda.salas.some((s) => s.id === fixa) ? fixa : null, tipo_id: t, inicio: instante(h.dia, h.min, sessao.fuso), duracao_min: agenda.duracaoDe(prof, t), encaixe, nota: null, espera_id: null });
  guardada = null;
  if (!x) c.horario = id;
  return x ? encaixa(c, x, () => marca(c, true)) : true;
}
const naAgenda = (c: Caso): Promise<void> => {
  const h = c.v<Hora>('quando');
  const t = c.v<Id>('tipo'), prof = c.v<Id>('prof');
  pedidos.marcar = { paciente: pessoa(c), ...(t && { tipo_id: t }), ...(h && prof && { vaga: { profissional_id: prof, inicio: instante(h.dia, h.min, sessao.fuso) } }) };
  rota.vai('/agenda');
  return Promise.resolve();
};

/* ---------- papel que se assina ---------- */
const modelos = async (): Promise<ModeloDocumento[]> =>
  le<{ itens: ModeloDocumento[] }>(`/documentos/modelos${sessao.areas[0] ? `?area=${sessao.areas[0]}` : ''}`).then((x) => x.itens.filter((m) => m.ativo), () => modelosDeQuemAtende());
type Acha = (m: ModeloDocumento) => boolean;
const SEM_MODELO = 'A clínica desligou este modelo de documento. A gerência liga em Documentos.';
/** Diz antes de a pessoa preencher, e não depois do toque. */
async function temPapel(c: Caso, acha: Acha): Promise<void> {
  const l = await modelos().catch(() => null);
  if (l && !l.some(acha)) c.nao = SEM_MODELO;
}
async function papel(c: Caso, acha: Acha, campos: Record<string, string>): Promise<void> {
  const q = pessoa(c)!;
  const l = (await modelos()).filter(acha);
  // "Atestado de vacinação": o nome do modelo que a frase disse vem antes.
  const dito = semAcento(c.p.frase);
  const m = l.find((x) => semAcento(x.nome).split(' ').some((w) => w.length > 4 && w !== 'atestado' && w !== 'pedido' && dito.includes(w))) ?? l[0];
  if (!m) throw new ErroApi(0, 'sem_modelo', SEM_MODELO);
  const chaves = new Set(m.perguntas.map((x) => semAcento(x)));
  const d = await pede<Documento>('POST', '/documentos', { id: c.id('papel', q.id, m.id, campos), paciente_id: q.id, modelo_id: m.id, atendimento_id: c.m.aberto?.id === q.id ? c.m.aberto.consulta : null, campos: Object.fromEntries(Object.entries(campos).filter(([k, v]) => v && chaves.has(k))) }, { repete: true });
  pedindo.preenche(c.r.diz(c));
  rota.vai(`/documentos/${d.id}`);
}
const doAtestado = (c: Caso): Acha => (c.p.papel ? (m) => /comparecimento/i.test(m.nome) || m.tipo === 'declaracao' : (m) => m.tipo === 'atestado');
const texto = (k: string, nome: string, d: { v: string; trecho: string } | undefined, falta: string | null): Campo =>
  d ? { k, nome, jeito: 'texto', ...daFrase(d), t: d.v, precisa: falta !== null } : vazio(k, nome, 'texto', falta ?? '', { precisa: falta !== null });

/* ---------- receita ---------- */
const comoUm = (r: Remedio): string => [r.nome, r.como].filter(Boolean).join(', ');
async function remedio(k: string, x: { nome: string; como: string; trecho: string }): Promise<Campo> {
  const base = { k, nome: 'Remédio', jeito: 'remedio' as const, precisa: true, trecho: x.trecho };
  const { itens } = await le<{ itens: Medicamento[] }>(`/medicamentos?busca=${encodeURIComponent(buscaDe(x.nome))}`).catch(() => ({ itens: [] as Medicamento[] }));
  const v = noCatalogo(x.nome, x.como, itens);
  const vira = (m: Medicamento): Remedio => ({ id: m.id, nome: m.nome, unidade: m.unidade, tipo: m.tipo, como: x.como });
  if (v.length === 1) return { ...base, v: vira(v[0]!), t: comoUm(vira(v[0]!)), de: 'da sua frase, no catálogo' };
  if (v.length) return { ...vazio(k, 'Remédio', 'remedio', `Qual ${x.nome.split(/\s+\d/)[0]}?`), trecho: x.trecho, t: x.como, opcoes: v.slice(0, 12).map((m) => ({ v: m.id, t: m.nome, sub: m.unidade, tipo: m.tipo })) };
  const fora: Remedio = { id: null, nome: x.nome, unidade: '', como: x.como };
  return { ...base, v: fora, t: comoUm(fora), de: 'da sua frase', ...(!conhece(x.nome.split(' ')[0]!) && { confere: 'Não conheço este nome. Entra como você escreveu, e a alergia confira você.' }) };
}
async function daUltima(c: Caso, so?: string[]): Promise<boolean> {
  const q = pessoa(c);
  c.campos = c.campos.filter((x) => !x.k.startsWith('r'));
  c.nao = '';
  if (!q) return false;
  const u = (await linhaDe(q.id).catch(() => [])).find((x) => x.tipo === 'receita' && x.situacao === 'assinada');
  const r = u && (await le<Receita>(`/receitas/${u.id}`).catch(() => null));
  const itens = (r?.itens ?? []).filter((i) => !so || so.some((n) => semAcento(i.nome).startsWith(semAcento(n))));
  itens.forEach((i, n) => {
    const v: Remedio = { id: i.medicamento_id, nome: i.nome, unidade: i.unidade, ...(i.tipo && { tipo: i.tipo }), ...(i.tipo_dito && { tipo_dito: true }), como: fraseDe(i) };
    c.poe({ k: `r${n}`, nome: 'Remédio', jeito: 'remedio', v, t: comoUm(v), de: `da receita de ${diaCurto(partes(r!.assinada_em ?? u!.quando, sessao.fuso).dia)}`, precisa: true });
  });
  if (!itens.length && !so) c.nao = `${q.nome} ainda não tem receita assinada aqui.`;
  return itens.length > 0;
}

/* ---------- recado e tarefa ---------- */
const DO_CANAL: Partial<Record<Cargo, RegExp>> = { Recepcao: /^recep/, Financeiro: /^financ/, Enfermagem: /^enferm/, Gerencia: /^(?:dire|geren)/ };
const canais = (): Opcao[] => [...(conversas.canais ?? []).filter((x) => !x.direta).map((x) => ({ v: `c:${x.id}`, t: conversas.nome(x), sub: plural(x.pessoas.length, 'pessoa', 'pessoas') })), ...conversas.gente.map((x) => ({ v: `u:${x.id}`, t: x.nome }))];
function paraOnde(p: ParaQuem): Opcao | undefined {
  const l = canais();
  if ('id' in p) return l.find((x) => x.v === `u:${p.id}`);
  const grupos = (conversas.canais ?? []).filter((x) => !x.direta);
  const g = 'cargo' in p ? grupos.find((x) => DO_CANAL[p.cargo]?.test(semAcento(x.nome ?? ''))) : [...grupos].sort((a, b) => b.pessoas.length - a.pessoas.length)[0];
  return l.find((x) => x.v === `c:${g?.id}`);
}
function para(c: Caso, padrao?: ParaQuem, de = ''): void {
  const dito = c.p.para;
  const x = dito ? paraOnde(dito.v) : padrao && paraOnde(padrao);
  const base = { k: 'para', nome: 'Para', jeito: 'escolha' as const, precisa: true, opcoes: canais() };
  if (c.p.qual) return c.poe(qualDeles('para', 'Para', c.p.qual, canais().filter((y) => y.v.startsWith('u:'))));
  if (x) c.poe({ ...base, v: x.v, t: x.t, de: dito ? 'da sua frase' : de, trecho: dito?.trecho });
  else c.poe(vazio('para', 'Para', 'escolha', 'Para quem vai o recado?', { opcoes: base.opcoes }));
}
async function manda(c: Caso): Promise<boolean> {
  const [t, id] = c.v<string>('para')!.split(':') as [string, Id];
  const canal = t === 'c' ? id : (await pede<{ id: Id }>('POST', '/recados/direta', { usuario_id: id }, { repete: true })).id;
  await pede('POST', `/recados/${canal}`, { id: c.id('recado', canal, c.v('texto'), pessoa(c)?.id), texto: c.v<string>('texto')!, ...(pessoa(c) && { paciente_id: pessoa(c)!.id }) }, { repete: true });
  void conversas.busca();
  avisos.mostra(`Recado enviado para ${c.acha('para')!.t}.`);
  return true;
}
const CARGO_DIZ: Partial<Record<Cargo, string>> = { Recepcao: 'Recepção', Financeiro: 'Financeiro', Enfermagem: 'Enfermagem', Gerencia: 'Gerência', Profissional: 'Quem atende' };

/* ---------- dinheiro ---------- */
const QUE: [RegExp, string][] = [
  [/aluguel|luz|energia|agua|internet|telefone|condominio|gas\b/, 'aluguel'], [/salario|funcionari|diarista|limpeza|vale|decimo/, 'equipe'], [/imposto|taxa|iss\b|das\b|inss|contador/, 'impostos'],
  [/luva|gaze|seringa|agulha|materia|mascara|anestesic|algodao|soro/, 'material'],
];
const categoria = (t: string): string => QUE.find(([r]) => r.test(semAcento(t)))?.[1] ?? 'outros';
const formaDita = (c: Caso): Campo[] => {
  const f = c.p.forma;
  return f ? [{ k: 'forma', nome: 'Como', jeito: 'escolha', ...daFrase(f), t: FORMAS.find((x) => x.v === f.v)?.t ?? '', opcoes: FORMAS }] : [];
};
/** O que se cobra e do que é. Desce só quando o pedido é de dinheiro. */
const cobra = () => import('./cobra');

const SETE = ['domingo', 'segunda', 'terca', 'quarta', 'quinta', 'sexta', 'sabado'];
/** "De manhã, às terças" nos campos da lista de espera. O que não é dia da semana nem parte do dia vai escrito, para quem liga ler. */
export function leQuando(dito: string): { dias: number[] | null; periodos: ('manha' | 'tarde' | 'noite')[] | null; preferencia: string | null } {
  const t = semAcento(dito), dias = SETE.flatMap((d, i) => (new RegExp(`\\b${d}`).test(t) ? [i] : [])), periodos = (['manha', 'tarde', 'noite'] as const).filter((x) => new RegExp(`\\b${x}`).test(t));
  const resto = t.replace(new RegExp(`\\b(?:${SETE.join('|')})s?(?:-feiras?)?\\b|\\b(?:manha|tarde|noite)s?\\b|\\bqualquer dia\\b|\\b(?:so|de|a|as|ao|aos|na|nas|no|nos|pela|pelas|para|pra|e|ou)\\b|[,. ]`, 'g'), '');
  return { dias: dias.length ? dias : null, periodos: periodos.length ? periodos : null, preferencia: resto ? dito.trim() : null };
}
/** O recado de quem avisou que se atrasa: quem é, a hora dela e para quem vai saem da agenda de hoje. */
function doAtraso(c: Caso): void {
  const q = pessoa(c), h = q && agenda.doDia(sessao.hoje).filter((x) => x.paciente.id === q.id && ['marcado', 'confirmado'].includes(x.situacao)).sort((a, b) => a.inicio.localeCompare(b.inicio))[0];
  c.nao = '';
  if (!q) return;
  if (!h) return void (c.nao = `${q.nome} não tem horário para chegar hoje.`);
  const prof = agenda.prof(h.profissional_id), dele = h.profissional_id !== c.m.eu.profissional_id && canais().find((x) => x.v.startsWith('u:') && semAcento(x.t) === semAcento(prof?.nome ?? ''));
  if (dele) c.poe({ k: 'para', nome: 'Para', jeito: 'escolha', precisa: true, opcoes: canais(), v: dele.v, t: dele.t, de: 'quem atende' });
  else para(c, { cargo: 'Recepcao', nome: 'Recepção' }, 'quem recebe na chegada');
  const n = c.p.minutos?.v, t = `${q.nome}, das ${hora(horaDe(h).min)}${dele ? '' : ` com ${prof?.curto ?? ''}`}, vai chegar ${n ? `${n} minutos depois` : 'depois da hora'}.`;
  c.poe({ k: 'texto', nome: 'Recado', jeito: 'texto', v: t, t, de: 'da agenda de hoje', precisa: true });
}

const DE: Record<Faz, Regra> = {
  receita: {
    titulo: () => 'Receita',
    async junta(c) {
      await quem(c);
      if (c.p.repete) return void (await daUltima(c));
      const l = c.p.remedios ?? [];
      // "Renova a losartana": sem dose na frase, vale a da última receita.
      if (l.length && l.every((x) => !x.como && !/\d/.test(x.nome)) && (await daUltima(c, l.map((x) => x.nome)))) return;
      for (const x of await Promise.all(l.map((y, n) => remedio(`r${n}`, y)))) c.poe(x);
    },
    async depois(c, k) {
      if (k === 'quem' && (c.p.repete || c.campos.some((x) => x.de.startsWith('da receita')))) await daUltima(c, c.p.repete ? undefined : c.p.remedios?.map((x) => x.nome));
    },
    leva(c) {
      const q = pessoa(c)!;
      const itens = c.campos.filter((x) => x.k.startsWith('r') && x.v).map((x) => {
        const r = x.v as Remedio;
        return itemDe({ id: r.id, nome: r.nome, unidade: r.unidade, ...(r.tipo && { tipo: r.tipo }), ...(r.tipo_dito && { tipo_dito: true }) }, r.como);
      });
      pedidos.receita = { paciente: q, atendimento_id: c.m.aberto?.id === q.id ? c.m.aberto.consulta : null, itens };
      if (itens.length) pedindo.preenche(c.r.diz(c));
      rota.vai('/receita');
      return Promise.resolve();
    },
    botao: () => 'Levar para a receita',
    diz: () => 'Alergia e remédio em uso são conferidos lá. Assinar é com você.',
  },
  atestado: {
    titulo: (c) => (c.p.papel ? 'Declaração de comparecimento' : 'Atestado'),
    async junta(c) {
      await Promise.all([quem(c), temPapel(c, doAtestado(c))]);
      if (c.p.papel) return;
      const d = c.p.dias, conta = c.m.atesta !== 'texto';
      if (d) c.poe({ k: 'dias', nome: 'Afastamento', jeito: 'numero', ...daFrase(d), t: dias(d.v), precisa: conta, confere: conta ? undefined : 'Este atestado não conta dias. Escreva no texto dele.' });
      else if (conta) c.poe(vazio('dias', 'Afastamento', 'numero', 'Quantos dias?'));
    },
    leva: (c) => papel(c, doAtestado(c), c.p.papel ? {} : { 'dias de afastamento': c.v('dias') ? dias(c.v<number>('dias')!) : '', motivo: c.p.motivo?.v ?? '' }),
    botao: () => 'Levar para o papel',
    diz: () => 'Você confere e emite com o seu PIN.',
  },
  exame: {
    titulo: () => 'Pedido de exame',
    async junta(c) {
      await Promise.all([quem(c), temPapel(c, (m) => m.tipo === 'exame')]);
      c.poe(texto('exames', 'Exames', c.p.exames, 'Quais exames?'));
    },
    leva: (c) => papel(c, (m) => m.tipo === 'exame', { exames: c.v<string>('exames')! }),
    botao: () => 'Levar para o papel',
    diz: () => 'Você confere e emite com o seu PIN.',
  },
  encaminha: {
    titulo: () => 'Encaminhamento',
    async junta(c) {
      await Promise.all([quem(c), temPapel(c, (m) => m.tipo === 'encaminhamento')]);
      c.poe(texto('area', 'Para onde', c.p.area, 'Para qual especialidade?'));
      if (c.p.motivo) c.poe(texto('motivo', 'Motivo', c.p.motivo, null));
    },
    leva: (c) => papel(c, (m) => m.tipo === 'encaminhamento', { especialidade: c.v<string>('area')!, resumo: c.v<string>('motivo') ?? '', motivo: c.v<string>('motivo') ?? '' }),
    botao: () => 'Levar para o papel',
    diz: () => 'Você confere e emite com o seu PIN.',
  },
  marcar: {
    titulo: (c) => (encaixe(c) ? 'Marcar encaixe' : 'Marcar horário'),
    async junta(c) {
      await quem(c);
      await Promise.all([comQuem(c), preco(c)]);
      tipo(c);
      await quando(c, c.v<Id>('prof'), c.v<Id>('tipo'));
    },
    async depois(c, k) {
      if (k === 'quem') await preco(c);
      if (k === 'quem' && !c.v('prof')) await comQuem(c);
      if (k === 'prof' || k === 'quem') tipo(c);
      if (k !== 'quando' && c.acha('quando')?.de !== 'você disse agora') await quando(c, c.v<Id>('prof'), c.v<Id>('tipo'));
      else daMao(c, c.v<Id>('prof'), c.v<Id>('tipo'));
    },
    aqui: (c) => marca(c, encaixe(c)),
    leva(c) {
      pedindo.preenche('Nada foi marcado ainda. Marcar é com você.');
      return naAgenda(c);
    },
    botao: (c) => (mesmo(c) ? 'Marcar mesmo assim' : encaixe(c) ? 'Marcar o encaixe' : 'Marcar'),
    diz: (c) => `${precos?.daConta(c.v<Id>('tipo'), c.v<Id>('prof'), pessoa(c)?.id) ?? ''}Dá para desfazer.`,
  },
  remarcar: {
    titulo: () => 'Mudar de horário',
    async junta(c) {
      await quem(c);
      await marcado(c, (x) => x.situacao === 'marcado' || x.situacao === 'confirmado', c.p.era?.v.dia ?? undefined, c.p.era?.v.hora, c.p.era?.trecho);
      const x = await doHorario(c);
      mesmaHora(c, x);
      if (c.p.prof && x) c.poe({ k: 'prof', nome: 'Com quem', jeito: 'escolha', ...daFrase(c.p.prof), t: agenda.prof(c.p.prof.v)?.nome ?? '', opcoes: agenda.profissionais.map((y) => ({ v: y.id, t: y.nome })) });
      else if (c.p.qual) c.poe(qualDeles('prof', 'Com quem', c.p.qual, agenda.profissionais.map((y) => ({ v: y.id, t: y.nome }))));
      if (await puxado(c, x)) return;
      await quando(c, c.p.qual ? null : (c.p.prof?.v ?? x?.profissional_id ?? null), x?.tipo_id ?? null);
    },
    async depois(c, k) {
      if (k === 'quem') await marcado(c, (x) => x.situacao === 'marcado' || x.situacao === 'confirmado', c.p.era?.v.dia ?? undefined, c.p.era?.v.hora, c.p.era?.trecho);
      const x = await doHorario(c);
      mesmaHora(c, x);
      const prof = c.v<Id>('prof') ?? x?.profissional_id ?? null;
      if (k !== 'quando' && (await puxado(c, x))) return;
      if (k !== 'quando') await quando(c, prof, x?.tipo_id ?? null);
      else daMao(c, prof, x?.tipo_id ?? null);
    },
    async aqui(c) {
      const x = await doHorario(c), h = c.v<Hora>('quando')!;
      if (!x) return false;
      agenda.aplica(x);
      const prof = c.v<Id>('prof') ?? x.profissional_id;
      guardada = null;
      c.horario = x.id;
      return agenda.move(x.id, { inicio: instante(h.dia, h.min, sessao.fuso), profissional_id: prof, sala_id: prof === x.profissional_id ? x.sala_id : (agenda.prof(prof)?.sala_id ?? null) });
    },
    botao: (c) => (mesmo(c) ? 'Mudar mesmo assim' : 'Mudar o horário'),
    diz: (c) => `Dá para desfazer. Avise ${nomeQuem(c) || `o ${pal.dono}`}.`,
  },
  desmarcar: {
    titulo: () => 'Desmarcar',
    async junta(c) {
      await quem(c);
      if (c.p.naoServe && !c.p.dia) return void (c.nao = `${c.p.naoServe.v} Diga o dia certo.`);
      await marcado(c, (x) => ['marcado', 'confirmado', 'chegou'].includes(x.situacao), c.p.dia?.v, c.p.hora?.v, c.p.dia?.trecho);
      await agenda.buscaCatalogo();
      const opcoes = (agenda.catalogo?.motivos ?? []).filter((m) => m.ativo && m.uso === 'cancelamento').map((m) => ({ v: m.nome, t: m.nome }));
      const dela = c.p.motivo, igual = dela && opcoes.find((o) => semAcento(o.t) === semAcento(dela.v));
      const d = dela && { ...dela, v: igual?.v ?? alta(dela.v) };
      c.poe(d ? { ...texto('motivo', 'Motivo', d, ''), opcoes } : vazio('motivo', 'Motivo', 'texto', 'Por que sai da agenda?', { opcoes }));
    },
    async depois(c, k) {
      if (k === 'quem') await marcado(c, (x) => ['marcado', 'confirmado', 'chegou'].includes(x.situacao), c.p.dia?.v, c.p.hora?.v, c.p.dia?.trecho);
    },
    async aqui(c) {
      const x = await doHorario(c), t = c.v<string>('motivo')!;
      if (!x) return false;
      agenda.aplica(x);
      const id = agenda.catalogo?.motivos.find((m) => m.ativo && m.uso === 'cancelamento' && m.nome === t)?.id;
      guardada = null;
      return agenda.passa(x.id, 'cancelado', id ? { motivo_id: id } : { motivo: t });
    },
    botao: () => 'Tirar da agenda',
    diz: () => 'Dá para desfazer.',
  },
  volta: {
    titulo: () => 'Pedir retorno',
    async junta(c) {
      await quem(c);
      const { dia: d, hora: h, turno } = c.p;
      c.poe(d ? { k: 'dia', nome: 'Voltar até', jeito: 'dia', ...daFrase(d), t: diaClaro(d.v, sessao.hoje), precisa: true } : vazio('dia', 'Voltar até', 'dia', 'Voltar em quanto tempo?'));
      if (h) c.poe({ k: 'hora', nome: 'De preferência', jeito: 'texto', ...daFrase(h), v: `às ${hora(h.v)}`, t: `às ${hora(h.v)}` });
      else if (turno) c.poe({ k: 'hora', nome: 'De preferência', jeito: 'texto', v: turno.trecho, t: turno.trecho, de: 'da sua frase', trecho: turno.trecho });
      await c.r.depois!(c, 'quem');
    },
    /** O prazo de volta mora na visita, e lá só cabe o dia. Sem visita na agenda, o pedido vai como tarefa, com tudo. */
    depois(c, k) {
      if (k !== 'quem') return Promise.resolve();
      const x = c.acha('hora');
      if (x) c.poe({ ...x, confere: visita(c) ? `O pedido leva só o dia. A hora fica de fora${c.m.sozinho ? '' : ': combine com a recepção'}.` : undefined });
      return Promise.resolve();
    },
    async aqui(c) {
      const q = pessoa(c)!, x = visita(c), em = c.v<Dia>('dia')!, recebe = !c.m.sozinho && c.m.tem('recados');
      if (!x) {
        await (await tarefas()).cria({ texto: `Marcar o retorno de ${q.nome} até ${diaCurto(em)}${c.v('hora') ? `, de preferência ${c.v<string>('hora')!}` : ''}`, prazo: null, paciente_id: q.id, ...(recebe && { para_cargo: 'Recepcao' as Cargo }) });
        avisos.mostra(recebe ? 'O pedido está com a recepção.' : 'Virou uma tarefa sua.');
        return true;
      }
      const agora = await le<Compromisso>(`/agenda/compromissos/${x.id}`);
      agenda.aplica(await pede<Compromisso>('POST', `/agenda/compromissos/${x.id}/retorno`, { versao: agora.versao, em }));
      avisos.mostra(`${q.nome} volta até ${diaCurto(em)}. ${c.m.sozinho ? 'Está na lista de retornos.' : 'A recepção vê na lista de retornos.'}`);
      return true;
    },
    botao: () => 'Pedir o retorno',
    diz: (c) => (pessoa(c) && !visita(c) ? `Sem atendimento seu na agenda de hoje, o pedido vira uma tarefa ${!c.m.sozinho && c.m.tem('recados') ? 'para a recepção' : 'sua'}.` : 'Dá para desfazer.'),
  },
  bloquear: {
    titulo: () => 'Fechar a agenda',
    junta(c) {
      const { p, m } = c;
      const opcoes = [...agenda.profissionais.map((x) => ({ v: `p:${x.id}`, t: x.nome })), ...(m.sozinho ? [] : [{ v: 'todos', t: 'Clínica inteira' }])];
      const base = { k: 'prof', nome: 'De quem', jeito: 'escolha' as const, precisa: true, opcoes };
      if (p.prof) c.poe({ ...base, ...daFrase(p.prof), v: `p:${p.prof.v}`, t: agenda.prof(p.prof.v)?.nome ?? '' });
      else if (p.qual) c.poe(qualDeles('prof', 'De quem', p.qual, opcoes));
      else if (p.todos) c.poe({ ...base, v: 'todos', t: 'Clínica inteira', de: 'da sua frase', trecho: p.todos.trecho });
      else if (m.eu.profissional_id) c.poe({ ...base, v: `p:${m.eu.profissional_id}`, t: agenda.prof(m.eu.profissional_id)?.nome ?? '', de: 'a sua agenda' });
      else if (agenda.profissionais.length === 1) c.poe({ ...base, v: `p:${agenda.profissionais[0]!.id}`, t: agenda.profissionais[0]!.nome, de: 'só uma pessoa atende' });
      else c.poe(vazio('prof', 'De quem', 'escolha', 'De quem é a agenda?', { opcoes }));
      if (p.naoServe && !p.dia) c.nao = `${p.naoServe.v} Diga o dia certo.`;
      const dia = p.dia?.v ?? m.hoje;
      const prof = agenda.prof(p.prof?.v ?? m.eu.profissional_id);
      const turnos = (prof ? [prof] : agenda.profissionais).flatMap((x) => x.expediente.filter((e) => e.dia === diaDaSemana(dia)));
      const abre = turnos.length ? Math.min(...turnos.map((e) => e.de_min)) : 480, fecha = turnos.length ? Math.max(...turnos.map((e) => e.ate_min)) : 1080;
      const de = p.hora?.v ?? p.turno?.v.de ?? abre;
      const fim = p.fim?.v ?? (p.hora ? Math.min(p.hora.v + 60, 1439) : p.turno?.v.ate) ?? fecha;
      const v: Periodo = { dia, ate: p.ate?.v ?? dia, de, fim: Math.max(fim, de + 15) };
      c.poe({ k: 'periodo', nome: 'Quando', jeito: 'periodo', v, t: dizPeriodo(v, abre, fecha), de: p.dia || p.hora || p.turno ? 'da sua frase' : 'hoje', trecho: [p.dia?.trecho, p.ate?.trecho, p.turno?.trecho, p.hora?.trecho].filter(Boolean).join(' ') || undefined, precisa: true, confere: p.hora && !p.fim ? 'Você não disse até quando: pus uma hora.' : p.dia?.palpite || p.hora?.palpite ? 'Entendi assim. Confira.' : undefined });
      c.poe(p.motivo ? texto('motivo', 'Motivo', p.motivo, 'Por quê?') : { k: 'motivo', nome: 'Motivo', jeito: 'texto', v: 'Sem atendimento', t: 'Sem atendimento', de: 'você não disse', precisa: true });
      return Promise.resolve();
    },
    async aqui(c) {
      const f = fechado(c);
      const b = { id: c.id('fecha', f), ...f };
      const x = await agenda.fechaHorario(b);
      if (!x) return true;
      c.erro = x.codigo === 'tem_compromisso' ? `${x.message} Veja quem está marcado antes de fechar.` : x.message;
      c.saida = x.codigo === 'tem_compromisso' ? { t: 'Fechar e manter quem está marcado', faz: async () => !(await agenda.fechaHorario({ ...b, manter: true })) } : null;
      return false;
    },
    leva(c) {
      const v = c.v<Periodo>('periodo')!, q = c.v<string>('prof') ?? '';
      pedidos.fechar = { dia: v.dia, quem: q === 'todos' ? '' : q, ini: v.de, fim: v.fim, motivo: c.v<string>('motivo') ?? '' };
      pedindo.preenche('Nada foi fechado ainda. Fechar é com você.');
      rota.vai('/agenda');
      return Promise.resolve();
    },
    botao: () => 'Fechar a agenda',
    diz: (c) => (c.p.tudo ? 'Fecha o dia para novos horários. Quem já está marcado continua: desmarque cada um na agenda.' : 'Ninguém marca enquanto estiver fechado. Dá para desfazer.'),
  },
  receber: {
    titulo: () => 'Receber',
    async junta(c) {
      await quem(c);
      const { valor } = c.p;
      if (valor) c.poe({ k: 'valor', nome: 'Valor', jeito: 'reais', ...daFrase(valor), t: reais(valor.v), precisa: true });
      for (const f of formaDita(c)) c.poe(f);
      await (await cobra()).doBalcao(c);
    },
    async depois(c, k) {
      if (k === 'quem') await (await cobra()).doBalcao(c);
    },
    async leva(c) {
      const h = c.v<Id>('horario'), valor = c.v<number>('valor'), forma = c.v<Forma>('forma');
      // Parcelado é para o Caixa, que tem os vencimentos. O resto recebe na hora, com ou sem horário hoje.
      if (h || (c.p.vezes?.v ?? 1) === 1) {
        const caminho = h || `paciente/${pessoa(c)!.id}`;
        pedindo.receber = { ...(h && { compromisso: h }), caminho, b: await le<Balcao>(`/balcao/${caminho}`), valor, forma };
        pedindo.preenche('Confirme quando o dinheiro estiver na mão.');
        return;
      }
      pedidos.lanca = { tipo: 'entrada', descricao: `Recebimento de ${pessoa(c)!.nome}`, valor, vence: null, parcelas: c.p.vezes?.v ?? 1, forma, categoria: 'atendimentos', paciente: pessoa(c) };
      pedindo.preenche('Entra como previsto. Lançar é com você.');
      rota.vai('/caixa');
    },
    botao: () => 'Abrir o recebimento',
    diz: () => 'Nada entra no caixa antes de você confirmar.',
  },
  pix: {
    titulo: () => 'Cobrar no Pix',
    async junta(c) {
      await quem(c);
      await (await cobra()).doPix(c, await pelaFrente());
    },
    async depois(c, k) {
      if (k !== 'valor') await (await cobra()).doPix(c, await pelaFrente(), k);
    },
    aqui: async (c) => (await cobra()).gera(c),
    leva: async (c) => (await cobra()).leva(c),
    botao: () => 'Gerar o Pix',
    diz: () => 'Só entra no caixa depois de confirmado.',
  },
  despesa: {
    titulo: () => 'Despesa',
    junta(c) {
      const { p } = c;
      c.poe(texto('texto', 'O que é', p.texto, 'Do que é a despesa?'));
      c.poe(p.valor ? { k: 'valor', nome: 'Valor', jeito: 'reais', ...daFrase(p.valor), t: reais(p.valor.v), precisa: true } : vazio('valor', 'Valor', 'reais', 'Quanto?'));
      const passou = p.dia && p.dia.v < sessao.hoje;
      c.poe(p.dia && !passou ? { k: 'dia', nome: 'Vence', jeito: 'dia', ...daFrase(p.dia), t: diaClaro(p.dia.v, sessao.hoje) } : { k: 'dia', nome: 'Vence', jeito: 'dia', v: sessao.hoje, t: diaClaro(sessao.hoje, sessao.hoje), confere: passou ? `Você disse ${diaClaro(p.dia!.v, sessao.hoje).toLowerCase()}, que já passou. Aqui entra com a data de hoje.` : undefined, de: passou ? 'esse dia já passou' : p.naoServe ? p.naoServe.v : 'você não disse', trecho: p.dia?.trecho });
      if (p.mensal) c.poe({ k: 'mensal', nome: 'Repete', jeito: 'escolha', ...daFrase(p.mensal), v: 'mes', t: 'todo mês', opcoes: [{ v: 'mes', t: 'Todo mês' }, { v: 'uma', t: 'Só desta vez' }] });
      if (p.vezes) c.poe({ k: 'vezes', nome: 'Parcelas', jeito: 'numero', ...daFrase(p.vezes), t: `${p.vezes.v} vezes` });
      for (const f of formaDita(c)) c.poe(f);
      return Promise.resolve();
    },
    leva(c) {
      const t = c.v<string>('texto')!;
      pedidos.lanca = { tipo: 'saida', descricao: t, valor: c.v<number>('valor'), vence: c.v<Dia>('dia'), parcelas: c.v('mensal') === 'mes' ? 12 : Math.min(24, Math.max(1, c.v<number>('vezes') ?? 1)), ...(c.v('mensal') === 'mes' && { mensal: true }), forma: c.v<Forma>('forma'), categoria: CATEGORIAS.saida.some((x) => x.v === categoria(t)) ? categoria(t) : 'outros' };
      pedindo.preenche('Entra como previsto. Lançar é com você.');
      rota.vai('/caixa');
      return Promise.resolve();
    },
    botao: () => 'Levar para o caixa',
    diz: () => 'Nada entra no caixa antes de você confirmar.',
  },
  recado: {
    titulo: () => 'Recado',
    async junta(c) {
      if (!conversas.canais) await conversas.busca();
      if (c.p.atrasa) {
        await quem(c);
        return doAtraso(c);
      }
      para(c);
      if (c.p.quem || c.p.dela) await quem(c, false);
      // O nome não é da equipe nem do cadastro: a pessoa fica sabendo, e escolhe para quem vai.
      const a = c.acha('para');
      if (c.p.quem && a?.v === null && !c.acha('quem')) c.poe({ ...a, pede: `Não achei ${alta(c.p.quem.v)}. Para quem vai o recado?`, trecho: c.p.quem.trecho });
      c.poe(texto('texto', 'Recado', c.p.texto, 'O que dizer?'));
    },
    depois(c, k) {
      if (c.p.atrasa && k === 'quem') doAtraso(c);
      return Promise.resolve();
    },
    aqui: manda,
    botao: () => 'Enviar',
    diz: () => 'Dá para desfazer durante uma hora.',
  },
  atraso: {
    titulo: () => 'Avisar que atrasou',
    async junta(c) {
      if (!conversas.canais) await conversas.busca();
      const n = c.p.minutos;
      c.poe(n ? { k: 'minutos', nome: 'Atraso', jeito: 'numero', ...daFrase(n), t: `${n.v} min`, precisa: true } : vazio('minutos', 'Atraso', 'numero', 'Quantos minutos?'));
      para(c, { cargo: 'Recepcao', nome: 'Recepção' }, 'quem fala com quem espera');
      await c.r.depois!(c, 'minutos');
    },
    depois(c, k) {
      const n = c.v<number>('minutos');
      if (k !== 'minutos' || !n) return Promise.resolve();
      const meu = c.m.eu.profissional_id;
      const h = agenda.doDia(sessao.hoje).filter((x) => x.profissional_id === meu && ['marcado', 'confirmado', 'chegou'].includes(x.situacao)).slice(0, 3);
      const t = `Vou atrasar ${n} minutos.${h.length ? ` ${h.length > 1 ? 'Os próximos são' : 'A próxima pessoa é'} ${h.map((x) => `${x.paciente.nome}, ${hora(horaDe(x).min)}`).join('; ')}.` : ''}`;
      c.poe({ k: 'texto', nome: 'Recado', jeito: 'texto', v: t, t, de: h.length ? 'da agenda de hoje' : 'da sua frase', precisa: true });
      return Promise.resolve();
    },
    aqui: manda,
    botao: () => 'Avisar',
    diz: () => 'Vai para a equipe, não para quem espera.',
  },
  tarefa: {
    titulo: (c) => (c.p.vira ? 'Pedir para a recepção' : 'Tarefa'),
    async junta(c) {
      const { p } = c;
      if (!conversas.canais) await conversas.busca();
      // Pedido de horário leva o dia e a hora no texto: são da consulta, não do prazo.
      const l = p.texto && !p.vira && (await tarefas()).lida(p.texto.v);
      const t = l && l.texto.length > 1 ? alta(l.texto.replace(/^(?:de|que|para|pra) (?=\S)/i, '')) : p.texto?.v;
      c.poe(p.texto && t ? { ...texto('texto', 'O que fazer', p.texto, ''), v: t, t } : vazio('texto', 'O que fazer', 'texto', 'O que precisa ser feito?'));
      const x = p.para?.v;
      const opcoes = [{ v: 'eu', t: 'Você' }, ...(c.m.sozinho ? [] : [...conversas.gente.map((y) => ({ v: `u:${y.id}`, t: y.nome })), ...Object.entries(CARGO_DIZ).map(([v, y]) => ({ v: `k:${v}`, t: y! }))])];
      const v = !x || 'todos' in x ? 'eu' : 'id' in x ? `u:${x.id}` : `k:${x.cargo}`;
      if (p.qual) c.poe(qualDeles('para', 'Para', p.qual, opcoes));
      else c.poe({ k: 'para', nome: 'Para', jeito: 'escolha', v, t: x && !('todos' in x) ? x.nome : 'Você', de: p.vira ? 'quem marca é ela' : x ? 'da sua frase' : 'você não disse', trecho: p.para?.trecho || undefined, opcoes });
      if (l && l.prazo) c.poe({ k: 'prazo', nome: 'Prazo', jeito: 'quando', v: partes(l.prazo, sessao.fuso), t: dizPrazo(partes(l.prazo, sessao.fuso)), de: 'da sua frase', confere: l.falta || undefined });
      // Lembrete sem dia nem hora: a pessoa diz quando, ou guarda assim mesmo.
      else if (p.lembra && !p.vira) c.poe(vazio('prazo', 'Prazo', 'quando', 'Que dia e que hora?', { precisa: false }));
      if (p.quem || p.dela) await quem(c, false);
    },
    async aqui(c) {
      const [t, id] = (c.v<string>('para') ?? 'eu').split(':');
      const h = c.v<Hora>('prazo');
      await (await tarefas()).cria({ texto: c.v<string>('texto')!, prazo: h && instante(h.dia, h.min, sessao.fuso), ...(t === 'u' && { para: id }), ...(t === 'k' && { para_cargo: id as Cargo }), ...(pessoa(c) && { paciente_id: pessoa(c)!.id }) });
      avisos.mostra(`Tarefa criada para ${t === 'eu' ? 'você' : c.acha('para')!.t}${h ? `: ${dizPrazo(h).toLowerCase()}` : ''}.`);
      return true;
    },
    botao: (c) => (c.p.vira ? 'Mandar o pedido' : 'Criar a tarefa'),
    diz: (c) => (c.p.vira ? 'O seu acesso não mexe nisto: o pedido chega como tarefa.' : 'Dá para desfazer.'),
  },
  baixa: {
    titulo: () => 'Baixa no estoque',
    async junta(c) {
      const { p } = c;
      const l = (await le<{ itens: ItemEstoque[] }>('/estoque')).itens.filter((i) => i.ativo);
      const w = semAcento(p.item?.v ?? '').split(/\s+/).filter((x) => x.length > 2).map((x) => x.replace(/(?:s|es)$/, ''));
      const pontos = (i: ItemEstoque): number => w.filter((x) => semAcento(i.nome).includes(x)).length;
      const melhor = Math.max(0, ...l.map(pontos));
      const v = melhor ? l.filter((i) => pontos(i) === melhor) : [];
      const opcao = (i: ItemEstoque): Opcao => ({ v: i.id, t: i.nome, sub: `${plural(i.saldo, i.unidade, i.unidades)} na prateleira` });
      c.poe(v.length === 1 ? { k: 'item', nome: 'Item', jeito: 'escolha', ...daFrase(p.item!), v: v[0]!.id, t: v[0]!.nome, precisa: true, opcoes: l.map(opcao) } : vazio('item', 'Item', 'escolha', v.length ? 'Qual deles?' : 'Não achei no estoque. Qual é?', { trecho: p.item?.trecho, opcoes: (v.length ? v : l).map(opcao) }));
      const q = p.quantidade;
      c.poe(q ? { k: 'quantidade', nome: 'Quantidade', jeito: 'numero', ...daFrase(q), t: String(q.v), precisa: true } : { k: 'quantidade', nome: 'Quantidade', jeito: 'numero', v: 1, t: '1', de: 'você não disse', precisa: true });
    },
    leva(c) {
      const id = c.v<Id>('item')!;
      pedidos.estoque = { id, n: c.v<number>('quantidade') ?? 1 };
      pedindo.preenche('O lote que vence primeiro sai antes. Lançar é com você.');
      rota.vai('/estoque');
      return Promise.resolve();
    },
    botao: () => 'Abrir o item',
    diz: () => 'Nada sai do estoque antes de você lançar.',
  },
  mensagem: {
    titulo: (c) => (c.p.motivo ? 'Confirmar horário' : 'Mensagem'),
    async junta(c) {
      await quem(c);
      await c.r.depois!(c, 'quem');
    },
    async depois(c, k) {
      if (k !== 'quem') return;
      const q = pessoa(c), n = primeiro(q?.nome ?? '');
      if (!c.p.motivo) return void (c.acha('texto') ?? c.poe(texto('texto', 'Mensagem', c.p.texto, 'O que dizer?')));
      const x = q && (await pelaFrente()).filter((y) => y.paciente.id === q.id && ['marcado', 'confirmado'].includes(y.situacao)).sort((a, b) => a.inicio.localeCompare(b.inicio))[0];
      c.nao = q && !x ? `${q.nome} não tem horário marcado para confirmar.` : '';
      if (!x) return c.tira('texto');
      const h = horaDe(x);
      const t = `Oi, ${n}! Seu horário aqui na ${sessao.clinica?.nome ?? 'clínica'} é ${diaClaro(h.dia, sessao.hoje).toLowerCase()} às ${hora(h.min)}, com ${agenda.prof(x.profissional_id)?.nome ?? ''}. Pode confirmar?`;
      c.poe({ k: 'texto', nome: 'Mensagem', jeito: 'texto', v: t, t, de: 'da agenda', precisa: true });
    },
    async aqui(c) {
      await pede<Mensagem>('POST', '/mensagens', { id: c.id('mensagem', pessoa(c)!.id, c.v('texto')), paciente_id: pessoa(c)!.id, texto: c.v<string>('texto')!, assunto: c.p.motivo ? 'confirmacao' : 'aviso' }, { repete: true });
      avisos.mostra(`Mensagem pronta, nos Recados, para ${pessoa(c)!.nome}.`);
      return true;
    },
    botao: () => 'Deixar pronta',
    diz: () => 'Nada sai sozinho: ela espera em Mensagens prontas, nos Recados.',
  },
  chegou: doEstado('chegou', 'chegou', 'Marcar a chegada'),
  faltou: doEstado('faltou', 'faltou', 'Marcar a falta'),
  confirmou: doEstado('confirmou', 'confirmado', 'Marcar como confirmado'),
  espera: {
    titulo: () => 'Pôr na lista de espera',
    async junta(c) {
      const { p } = c;
      await quem(c);
      const base = { k: 'prof', nome: 'Com quem', jeito: 'escolha' as const, precisa: true, opcoes: [{ v: 'todos', t: 'Qualquer pessoa' }, ...agenda.profissionais.map((x) => ({ v: x.id, t: x.nome }))] };
      if (p.qual) c.poe(qualDeles('prof', 'Com quem', p.qual, agenda.profissionais.map((x) => ({ v: x.id, t: x.nome }))));
      else if (p.prof) c.poe({ ...base, ...daFrase(p.prof), t: agenda.prof(p.prof.v)?.nome ?? '' });
      else if (agenda.profissionais.length > 1) c.poe({ ...base, v: 'todos', t: 'Qualquer pessoa', de: 'você não disse' });
      tipo(c);
      c.poe(p.pode ? { ...texto('pode', 'Quando pode', p.pode, null), v: p.pode.v } : { k: 'pode', nome: 'Quando pode', jeito: 'texto', v: 'qualquer dia', t: 'qualquer dia', de: 'você não disse' });
      await c.r.depois!(c, 'quem');
    },
    async depois(c, k) {
      if (k === 'prof') tipo(c);
      if (k !== 'quem') return;
      const q = pessoa(c), x = c.acha('quem');
      if (!q || !x) return;
      await agenda.buscaEspera();
      if (agenda.espera.some((y) => y.paciente.id === q.id)) c.poe({ ...x, confere: 'Já está na lista de espera. Entra outra vez?' });
    },
    async aqui(c) {
      const q = pessoa(c)!, prof = c.v<string>('prof'), t = c.v<Id>('tipo')!, dito = c.v<string>('pode') ?? '', so = prof && prof !== 'todos' ? prof : (agenda.profissionais.length === 1 ? agenda.profissionais[0]!.id : null);
      const x = await agenda.poeNaEspera({ id: c.id('espera', q.id, so, t, dito), paciente: q, profissional_id: so, tipo_id: t, aviso_min: null, ...leQuando(dito) });
      if (x) c.erro = x.message;
      return !x;
    },
    botao: () => 'Pôr na lista',
    diz: () => 'Quando abrir vaga, a Silvea mostra quem cabe. Dá para desfazer.',
  },
  cadastra: {
    titulo: () => 'Cadastrar',
    async junta(c) {
      const { quem: dito, fone } = c.p;
      if (!dito) return c.poe(vazio('quem', pal.Um, 'paciente', 'Qual é o nome?'));
      const { certos } = c.m.pode('VerFichaPaciente') ? await acha(dito.v, { doPedido: (w) => ehDoPedido(w, c.m), tutor: pal.bicho }) : { certos: [] };
      // Nome que já tem ficha não vira outra sem alguém olhar: são duas fichas da mesma pessoa.
      c.poe(vazio('quem', pal.Um, 'paciente', certos.length ? `Já há ficha com este nome. É ${certos.length > 1 ? 'uma destas' : 'esta pessoa'}?` : `Ficha nova para ${alta(dito.v)}`, {
        trecho: dito.trecho, novo: [alta(dito.v), fone?.v].filter(Boolean).join(', '),
        ...(certos.length && { opcoes: certos.slice(0, 6).map((x) => ({ v: x.id, t: nomeDe(x), sub: x.nascimento ? `nasceu em ${diaCheio(x.nascimento)}` : '' })) }),
      }));
    },
    leva(c) {
      rota.vai(`/pacientes/${pessoa(c)!.id}`);
      return Promise.resolve();
    },
    botao: () => 'Abrir a ficha',
    diz: () => 'Só o nome é preciso. O resto entra quando der.',
  },
  ficha: {
    titulo: () => 'Abrir a ficha',
    junta: (c) => quem(c),
    leva(c) {
      rota.vai(`/pacientes/${pessoa(c)!.id}`);
      return Promise.resolve();
    },
    botao: () => 'Abrir a ficha',
    diz: () => '',
  },
  imprimir: {
    titulo: () => 'Imprimir a agenda',
    junta(c) {
      const { p, m } = c;
      const semana = Boolean(p.ate) || /semana/i.test(p.frase);
      const d = p.dia;
      c.poe({ k: 'dia', nome: semana ? 'Semana de' : 'Dia', jeito: 'dia', ...(d ? daFrase(d) : { v: m.hoje, de: 'você não disse' }), t: diaClaro(semana ? segunda(d?.v ?? m.hoje) : (d?.v ?? m.hoje), m.hoje), precisa: true });
      const id = p.prof?.v;
      if (p.qual) c.poe(qualDeles('prof', 'De quem', p.qual, agenda.profissionais.map((x) => ({ v: x.id, t: x.nome }))));
      else if (agenda.profissionais.length > 1) c.poe({ k: 'prof', nome: 'De quem', jeito: 'escolha', v: id ?? 'todos', t: id ? (agenda.prof(id)?.nome ?? '') : 'Todos que atendem', de: id ? 'da sua frase' : 'você não disse', trecho: p.prof?.trecho, opcoes: [{ v: 'todos', t: 'Todos que atendem' }, ...agenda.profissionais.map((x) => ({ v: x.id, t: x.nome }))] });
      return Promise.resolve();
    },
    leva(c) {
      const q = c.v<string>('prof') ?? 'todos';
      pedindo.papel = { dia: c.v<Dia>('dia')!, quanto: Boolean(c.p.ate) || /semana/i.test(c.p.frase) ? 'semana' : 'dia', quem: q === 'todos' ? '' : q };
      return Promise.resolve();
    },
    botao: () => 'Ver a folha',
    diz: () => '',
  },
};
function fechado(c: Caso): { profissional_id: Id | null; sala_id: null; inicio: string; fim: string; motivo: string } {
  const v = c.v<Periodo>('periodo')!, q = c.v<string>('prof')!;
  return { profissional_id: q === 'todos' ? null : q.slice(2), sala_id: null, inicio: instante(v.dia, v.de, sessao.fuso), fim: instante(v.ate, v.fim, sessao.fuso), motivo: c.v<string>('motivo')!.trim() };
}

export const caso = (p: Passo, m: Mundo): Caso => new Caso(p, m, DE[p.faz]);
/** O passo da pessoa: faz aqui, se der, ou leva à tela. Devolve se acabou e se saiu da busca. O código do Pix precisa de lugar para aparecer: fora da conversa, é a janela de receber. */
export async function segue(c: Caso, levar = !c.r.aqui || c.faz === 'pix'): Promise<'feito' | 'levado' | null> {
  c.indo = true;
  c.erro = '';
  c.saida = null;
  try {
    if (levar) {
      await c.r.leva!(c);
      return 'levado';
    }
    if (!(await c.r.aqui!(c))) return null;
    c.feito = true;
    return 'feito';
  } catch (e) {
    c.erro = recado(e);
    return null;
  } finally {
    c.indo = false;
  }
}
