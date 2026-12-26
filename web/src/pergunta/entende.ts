import { semAcento } from '../nucleo/texto';
import { diaCurto, diaDaSemana, diaFalado, MESES, SEMANA, segunda, somaDias } from '../nucleo/tempo';
import type { Dia } from '../nucleo/tipos';
import { dePessoa, deRemedio, type DePessoa, type DeRemedio } from './dito';

/**
 * A pergunta em português vira uma conta que o sistema já sabe fazer. É por regras: sem modelo, sem mandar nada
 * para fora, e a mesma pergunta dá sempre a mesma resposta. O que não casa com nada devolve nulo.
 */
export type Tema = 'entrou' | 'saiu' | 'deve' | 'confirmar' | 'faltou' | 'atendidos' | 'livre' | 'esperando' | 'acabando' | 'quem_vem' | 'valeu' | 'remedio' | 'pessoa';
export interface Quando { de: Dia; ate: Dia; diz: string }
/** Parte do dia, em minutos. */
export interface Turno { de: number; ate: number; diz: string }
/** `aberto`: a pessoa não disse o dia. `texto` vai sem acento, para achar o tipo de atendimento. */
export interface Pedido { tema: Tema; quando: Quando; quem: string; turno: Turno | null; aberto: boolean; texto: string; remedio?: DeRemedio; pessoa?: DePessoa }

const TEMAS: [Tema, RegExp][] = [
  ['valeu', /\b(se pag\w+|vale a pena|valeu|silvea)\b/],
  // "Tem horário com a Marina?" pergunta por vaga; "tem horário marcado?" pergunta por quem vem.
  ['livre', /\b(livres?|vagas?|vago|cabe|encaix\w*|espaco)\b|\bproximo horario\b(?! marcad)|\b(tem|ha|teria|sobrou|consegue|consigo) (algum |um |uma )?(horario|hora)s?\b(?! marcad)|\bquando\b.*\b(pode|atende)\b|\b(da|posso|quero) (para |pra )?(marcar|agendar)\b/],
  ['deve', /\b(dev\w+|atrasad\w+|vencid\w+|nao pag\w+|inadimpl\w+|receber)\b/],
  ['confirmar', /\b(confirm\w+)\b/],
  ['faltou', /\b(falt(ou|aram|as?|osos?)|nao veio|nao vieram)\b/],
  ['acabando', /\b(acab\w+|estoque|repor|comprar|vencendo)\b/],
  ['esperando', /\b(esper\w+|recepcao|na sala|chegou|chegaram)\b/],
  ['saiu', /\b(sai\w*|gast\w+|despesas?|pagamos|paguei)\b/],
  ['entrou', /\b(entr(ou|aram|a|adas?)|faturam\w*|fatur\w+|recebemos|recebi|recebeu|ganh\w+|caixa|dinheiro)\b/],
  ['atendidos', /\b(atend\w+|pacientes?|consultas?|pessoas?)\b/],
  ['quem_vem', /\b(vem|marcad\w+|agenda|horario)\b/],
];

const fimDoMes = (a: number, m: number): Dia => new Date(Date.UTC(a, m + 1, 0)).toISOString().slice(0, 10);
const inicioDoMes = (a: number, m: number): Dia => new Date(Date.UTC(a, m, 1)).toISOString().slice(0, 10);

/** Para trás é o passado do dinheiro e das faltas; para a frente, a agenda. "Segunda" depende de qual dos dois. */
function quando(t: string, hoje: Dia, frente: boolean, doMes: boolean): Quando {
  const um = (d: Dia, diz = diaFalado(d, hoje)): Quando => ({ de: d, ate: d, diz });
  if (/\banteontem\b/.test(t)) return um(somaDias(hoje, -2), 'anteontem');
  if (/\bontem\b/.test(t)) return um(somaDias(hoje, -1), 'ontem');
  if (/\bdepois de amanha\b/.test(t)) return um(somaDias(hoje, 2), 'depois de amanhã');
  if (/\bamanha\b/.test(t)) return um(somaDias(hoje, 1), 'amanhã');
  if (/\b(hoje|agora)\b/.test(t)) return um(hoje, 'hoje');
  const s = segunda(hoje);
  if (/\bsemana (passada|anterior)\b/.test(t)) return { de: somaDias(s, -7), ate: somaDias(s, -1), diz: 'na semana passada' };
  if (/\b(semana que vem|proxima semana)\b/.test(t)) return { de: somaDias(s, 7), ate: somaDias(s, 13), diz: 'na semana que vem' };
  if (/\bsemana\b/.test(t)) return { de: s, ate: somaDias(s, 6), diz: 'nesta semana' };
  const [ano, mes] = [Number(hoje.slice(0, 4)), Number(hoje.slice(5, 7)) - 1];
  if (/\bmes (passado|anterior)\b/.test(t)) return { de: inicioDoMes(ano, mes - 1), ate: fimDoMes(ano, mes - 1), diz: `em ${MESES[(mes + 11) % 12]}` };
  if (/\bmes\b/.test(t)) return { de: inicioDoMes(ano, mes), ate: fimDoMes(ano, mes), diz: 'neste mês' };
  const semDia = doMes ? { de: inicioDoMes(ano, mes), ate: fimDoMes(ano, mes), diz: 'neste mês' } : um(hoje, 'hoje');
  const m = MESES.findIndex((x) => new RegExp(`\\b${semAcento(x)}\\b`).test(t));
  if (m >= 0) {
    const a = frente ? (m < mes ? ano + 1 : ano) : m > mes ? ano - 1 : ano;
    return { de: inicioDoMes(a, m), ate: fimDoMes(a, m), diz: a === ano ? `em ${MESES[m]}` : `em ${MESES[m]} de ${a}` };
  }
  const data = /\b(\d{1,2})\/(\d{1,2})\b/.exec(t);
  if (data) {
    const [d, x] = [Number(data[1]), Number(data[2])];
    const dia = `${ano}-${String(x).padStart(2, '0')}-${String(d).padStart(2, '0')}`;
    if (x >= 1 && x <= 12 && d >= 1 && dia <= fimDoMes(ano, x - 1)) return um(dia, `em ${diaCurto(dia)}`);
  }
  const w = SEMANA.findIndex((x) => new RegExp(`\\b${semAcento(x)}\\b`).test(t));
  if (w >= 0) {
    const d = somaDias(hoje, frente ? (w - diaDaSemana(hoje) + 7) % 7 || 7 : -((diaDaSemana(hoje) - w + 7) % 7 || 7));
    return um(d, `${w === 0 || w === 6 ? 'no' : 'na'} ${SEMANA[w]}, ${diaCurto(d)}`);
  }
  return semDia;
}

function turno(t: string): Turno | null {
  const h = /\b(depois|a partir|antes) d[ae]s? (\d{1,2})(?:h|:(\d\d))?/.exec(t);
  if (h && Number(h[2]) < 24) {
    const min = Number(h[2]) * 60 + Number(h[3] ?? 0);
    const diz = `${h[2]}${h[3] && h[3] !== '00' ? `:${h[3]}` : 'h'}`;
    return h[1] === 'antes' ? { de: 0, ate: min, diz: `antes das ${diz}` } : { de: min, ate: 1440, diz: `depois das ${diz}` };
  }
  if (/\btarde\b/.test(t)) return { de: 720, ate: 1080, diz: 'à tarde' };
  if (/\bnoite\b/.test(t)) return { de: 1080, ate: 1440, diz: 'à noite' };
  if (/\bmanha\b/.test(t)) return { de: 0, ate: 720, diz: 'de manhã' };
  return null;
}

export function entende(texto: string, hoje: Dia): Pedido | null {
  const t = semAcento(texto).replace(/[?!.,]/g, ' ').replace(/\s+/g, ' ').trim();
  const solto = { quando: { de: hoje, ate: hoje, diz: 'hoje' }, quem: '', turno: null, aberto: true, texto: t };
  const dela = t.replace(/\bdel([ae])\b/g, 'd$1 el$1');
  const remedio = deRemedio(dela);
  if (remedio) return { tema: 'remedio', ...solto, remedio };
  const pessoa = dePessoa(dela);
  if (pessoa) return { tema: 'pessoa', ...solto, pessoa };
  const tema = TEMAS.find(([, r]) => r.test(t))?.[0];
  if (!tema) return null;
  // "Quantas vagas" e "quem falta confirmar" olham para a frente; o resto conta o que já foi.
  const frente = tema === 'livre' || tema === 'confirmar' || tema === 'quem_vem' || (tema === 'atendidos' && /\b(tem|temos|vem|vou|marcad\w+)\b/.test(t));
  const quem = /\b(?:da|do|de|com)(?: [oa])? (?:dra?|enf|doutora?)? ?([a-z]{3,})\b/.exec(t.replace(/\bda (para|pra)\b|\b(da|do|de|com) (semana|mes|dia|hoje|amanha|ontem|manha|tarde|noite|estoque|caixa|agenda)\b/g, ''))?.[1] ?? /\b(?:dra?|enf|doutora?) ([a-z]{3,})\b/.exec(t)?.[1] ?? '';
  const q = quando(t, hoje, frente, tema === 'valeu');
  return { tema: tema === 'atendidos' && frente ? 'quem_vem' : tema, quando: q, quem, turno: turno(t), aberto: q.diz === 'hoje' && !/\b(hoje|agora)\b/.test(t), texto: t };
}
