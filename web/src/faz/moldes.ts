import { pal } from '../areas/palavras.svelte';
import { primeiro, semAcento } from '../nucleo/texto';
import type { Contexto, Passo } from './entende';

/**
 * O pedido que se repete vira atalho. Guarda só o molde, neste aparelho: sem nome, sem remédio, sem exame e sem
 * nada que alguém tenha escrito. O que muda de pessoa para pessoa é sempre dito de novo.
 */
export interface Molde { frase: string; /** Espera um nome no fim. */ quem: boolean }
export function molde(p: Passo, c: Contexto): Molde | null {
  const relativo = p.dia && !/\d+\/\d+|\bdia \d/.test(p.dia.trecho) ? ` ${p.dia.trecho.replace(/^(?:n?[ao]|em|para|pra) (?=[a-z]+(?:-feira)?$)/i, '')}` : '';
  const hora = p.hora ? ` ${p.hora.trecho}` : p.turno ? ` ${p.turno.trecho}` : '';
  if (p.vira) return null;
  switch (p.faz) {
    case 'atestado': return { frase: p.papel ? 'Declaração de comparecimento' : p.dias ? `Atestado de ${p.dias.v} ${p.dias.v === 1 ? 'dia' : 'dias'}` : 'Atestado', quem: true };
    case 'receita': return p.repete ? { frase: 'Repetir a última receita', quem: true } : null;
    case 'marcar': {
      const t = c.tipos.find((x) => x.id === p.tipo?.v)?.nome.toLowerCase();
      return t || relativo || p.encaixe ? { frase: `${p.encaixe ? 'Encaixar' : 'Marcar'}${t ? ` ${t}` : ''}${relativo}${hora}`, quem: true } : null;
    }
    case 'volta': return relativo ? { frase: `Retorno${relativo}`, quem: true } : null;
    case 'bloquear': return relativo ? { frase: `Fechar minha agenda${relativo}${hora}`, quem: false } : null;
    case 'mensagem': return p.motivo ? { frase: 'Mandar mensagem de confirmação', quem: true } : null;
    case 'atraso': return p.minutos ? { frase: `Vou atrasar ${p.minutos.v} minutos`, quem: false } : null;
    case 'imprimir': return { frase: `Imprimir a agenda${relativo || ' de hoje'}`, quem: false };
    default: return null;
  }
}

interface Guardado extends Molde { n: number; em: number }
const chave = (eu: string): string => `silvea:denovo:${eu}`;
const CABEM = 24;
function le(eu: string): Guardado[] {
  try {
    const v = JSON.parse(localStorage.getItem(chave(eu)) ?? '[]') as unknown;
    return Array.isArray(v) ? (v as Guardado[]).filter((x) => typeof x?.frase === 'string' && typeof x.n === 'number') : [];
  } catch {
    return [];
  }
}
export function lembra(eu: string, m: Molde | null, agora = Date.now()): void {
  if (!m) return;
  const l = le(eu);
  const ja = l.find((x) => semAcento(x.frase) === semAcento(m.frase));
  const novo = [{ ...m, n: (ja?.n ?? 0) + 1, em: agora }, ...l.filter((x) => x !== ja)].sort((a, b) => b.em - a.em).slice(0, CABEM);
  try {
    localStorage.setItem(chave(eu), JSON.stringify(novo));
  } catch {
    /* navegador que não guarda: fica sem atalho */
  }
}
/** Os que a pessoa mais pede. Um pedido só não é costume: precisa ter acontecido duas vezes. */
export const costuma = (eu: string): Molde[] => le(eu).filter((x) => x.n > 1).sort((a, b) => b.n - a.n || b.em - a.em).slice(0, 4);
export const esquece = (eu: string): void => {
  try {
    localStorage.removeItem(chave(eu));
  } catch {
    /* nada guardado */
  }
};

/** O que dá para pedir daqui: muda com a tela, a profissão, o cargo e quem está aberto. Todo exemplo é entendido. */
export function exemplos(c: Contexto, tela: string, aberto: string | null, outro: string | null, vez: number, repete = true): string[] {
  const n = aberto ?? outro;
  const q = (t: string): string | null => (n ? `${t} para ${primeiro(n)}` : null);
  const tipo = (r: RegExp): string => c.tipos.find((t) => r.test(t.nome))?.nome.toLowerCase() ?? 'horário';
  const atende = c.pode('EditarProntuario') && c.eu.profissional_id;
  const marca = c.pode('EditarAgenda');
  const l: [string[], string | null | false][] = [
    [['atendimento', 'pacientes', 'receita'], repete && atende && c.receita && c.pode('Prescrever') && q('Repetir a última receita')],
    [['atendimento', 'pacientes', 'documentos'], atende && q('Atestado de 2 dias')],
    [['atendimento', 'pacientes', 'documentos'], atende && c.exame && q('Pedir hemograma e glicemia')],
    [['atendimento', 'agenda'], atende && !marca && q('Retorno em 15 dias')],
    [['agenda', 'pacientes', ''], marca && q(`Marcar ${tipo(/retorno|sess/i)} na sexta de manhã`)],
    [['agenda', ''], marca && `Fechar ${c.eu.profissional_id ? 'minha agenda' : 'a clínica'} amanhã à tarde`],
    [['caixa', '', 'direcao'], c.pode('EditarFinanceiro') && 'Despesa de luz 230 reais vence dia 10'],
    [['agenda', 'caixa', ''], (c.pode('ReceberNoBalcao') || c.pode('EditarFinanceiro')) && n && `Receber 200 no pix de ${primeiro(n)}`],
    [['estoque'], c.tem('estoque') && 'Baixa de 2 luvas'],
    [['agenda', 'interno', 'pacientes'], c.pode('GerenciarCampanhas') && q('Mandar mensagem de confirmação')],
    [['', 'atendimento'], c.eu.profissional_id && !c.sozinho && c.tem('recados') && 'Vou atrasar 15 minutos'],
    [['interno', ''], c.tem('recados') && 'Me lembra de ligar para o laboratório às 15h'],
    [['agenda'], c.pode('VerAgenda') && 'Imprimir a agenda de amanhã'],
  ];
  const v = l.filter((x): x is [string[], string] => Boolean(x[1]));
  const daqui = v.filter(([t]) => t.includes(tela)).map(([, x]) => x);
  const resto = v.filter(([t]) => !t.includes(tela)).map(([, x]) => x);
  // Os da tela primeiro, e a cada vez que se abre a roda anda um.
  const gira = (a: string[]): string[] => (a.length ? [...a.slice(vez % a.length), ...a.slice(0, vez % a.length)] : a);
  return [...gira(daqui), ...gira(resto)].slice(0, 3);
}
export const dicaDeNome = (): string => `nome d${pal.dono === 'dono' ? 'o animal' : 'a pessoa'}`;
