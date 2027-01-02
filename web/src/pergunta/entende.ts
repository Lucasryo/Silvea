import { semAcento } from '../nucleo/texto';
import { diaCheio, diaCurto, diaDaSemana, diaFalado, MESES, SEMANA, segunda, somaDias } from '../nucleo/tempo';
import type { Dia } from '../nucleo/tipos';
import type { Forma } from '../dinheiro/tipos';
import { porInteiro } from '../faz/frase';
import { contaAlergia, dePessoa, deRemedio, type DePessoa, type DeRemedio } from './dito';

/**
 * A pergunta em português vira uma conta que o sistema já sabe fazer. É por regras: sem modelo, sem mandar nada
 * para fora, e a mesma pergunta dá sempre a mesma resposta. O que não casa com nada devolve nulo.
 */
export type Tema = 'entrou' | 'saiu' | 'deve' | 'confirmar' | 'faltou' | 'atendidos' | 'livre' | 'esperando' | 'acabando' | 'quem_vem' | 'valeu' | 'remedio' | 'pessoa' | 'proximo' | 'repasse';
export interface Quando { de: Dia; ate: Dia; diz: string }
/** Parte do dia, em minutos. */
export interface Turno { de: number; ate: number; diz: string }
/** `aberto`: a pessoa não disse o dia. `texto` vai sem acento, para achar o tipo de atendimento. */
export interface Pedido {
  tema: Tema; quando: Quando; quem: string; turno: Turno | null; aberto: boolean; texto: string; remedio?: DeRemedio; pessoa?: DePessoa;
  /** "Quem eu atendo", "minha agenda": só a de quem pergunta. */
  eu?: true;
  /** "Chama o próximo": além de quem é, a resposta traz como chamar. */
  chama?: true;
  /** "Quanto falta receber hoje?": só o que ainda não entrou, no dia dito. */
  falta?: true;
  /** "De pix", "no cartão": só o que entrou desse jeito. Cartão são os dois. */
  formas?: Forma[];
  /** "Quem desmarcou hoje?": os horários cancelados do dia, e não as faltas. */
  desmarcou?: true;
  /** O que a pergunta disse e a conta não sabe separar: "de pix", "de convênio". Com isto a resposta seria de outra pergunta, e por isso não sai. */
  sobrou?: string;
}

/** Quem está marcado e ainda não veio. "Quem falta chegar" não pergunta por quem faltou. */
export const AINDA_NAO = /\b(?:faltam?|(?:ainda )?nao) (?:ainda )?(?:cheg(?:ar|ou|aram)|vir(?:em)?)\b/;
/** "Quem mexeu na agenda da Nair?": isto está no Histórico, e nunca se responde com a lista da agenda. */
const AUTORIA = /\bquem (?:foi que |e que )?(?:mexeu|mudou|alterou|apagou|excluiu|(?:desmarcou|cancelou)(?= [ao] )|remarcou|marcou|criou|cadastrou|lancou|editou|recebeu)\b/;
const DESMARCOU = /\b(?:quem|quant[ao]s|alguem)(?: pacientes?| pessoas?)? (?:desmarc(?:ou|aram)|cancel(?:ou|aram))\b/;
/** O jeito de pagar. "Dinheiro" sozinho é o que entrou de todo jeito: a nota é "em dinheiro". */
const FORMAS: [RegExp, Forma[]][] = [
  [/\b(?:de|do|no|em|por|pelo|via|com) pix\b/, ['pix']], [/\b(?:de|do|no|em|pelo) cartao (?:de )?credito\b|\b(?:no|de|em) credito\b/, ['credito']], [/\b(?:de|do|no|em|pelo) cartao (?:de )?debito\b|\b(?:no|de|em) debito\b/, ['debito']],
  [/\b(?:de|do|no|em|por|pelo) cartao\b/, ['credito', 'debito']], [/\bem dinheiro\b|\bdinheiro vivo\b/, ['dinheiro']], [/\b(?:de|do|no|em|por|pelo) boleto\b/, ['boleto']], [/\b(?:de|por) transferencia\b/, ['transferencia']],
];
const PRA = '(?:(?:para|pra|a|de|que) )?';
/** Quanto é de quem atende. "Receber" sozinho é o que entra na clínica. */
const REPASSE = new RegExp(`\\brepasses?\\b|\\b(?:dra?|enf|doutora?)\\.?(?: (?!tem|vai|deve)[a-z]{3,}){0,3} (?:ja )?(?:tem|vai|deve) ${PRA}(?:receber|ganhar)\\b|\\bquanto (?:a|o) (?!clinica|gente|casa|convenio|equipe|paciente|silvea|caixa)[a-z]{3,}(?: [a-z]{3,})? (?:tem|vai) ${PRA}receber\\b`);
/** Uma pessoa só, a da vez. "Os próximos pacientes" é a lista. */
const PROXIMO = /\bproxim[oa] (?:paciente|pessoa|cliente|animal)\b|^(?:(?:ja |pode |agora |silvea )*(?:cham\w+|mand\w+ entrar|traz|traga|quem e|qual e|quem vem|cade|e) )?(?:[oa] )?(?:meu |minha )?proxim[oa](?: (?:da fila|a entrar|por favor|agora))?$|\bquem (?:vem|entra|atendo) (?:agora|em seguida|depois|na sequencia)\b/;
const CHAMA = /^(?:(?:ja|pode|agora|silvea) )*(?:cham\w+|mand\w+ entrar|traz|traga)\b/;
const TEMAS: [Tema, RegExp][] = [
  ['repasse', REPASSE],
  ['faltou', DESMARCOU],
  ['proximo', PROXIMO],
  ['quem_vem', AINDA_NAO],
  ['valeu', /\b(se pag\w+|vale a pena|valeu|silvea)\b/],
  // "Tem horário com a Marina?" pergunta por vaga; "tem horário marcado?" pergunta por quem vem.
  ['livre', /\b(livres?|vagas?|vago|cabe|encaix\w*|espaco)\b|\bproximo horario\b(?! marcad)|\b(tem|ha|teria|sobrou|consegue|consigo) (algum |um |uma )?(horario|hora)s?\b(?! marcad)|\bquando\b.*\b(pode|atende)\b|\b(da|posso|quero) (para |pra )?(marcar|agendar)\b/],
  // O que ainda vai entrar ou sair, antes do que já venceu.
  ['entrou', /\ba receber\b(?! d[aeo] )|\bfalt\w+ (?:para |pra |a )?(?:receber|entrar)\b(?=.*\b(?:hoje|amanha|semana|mes|dia)\b)|\b(?:vai|vao|vou|vamos|deve|devem) (?:entrar|receber|faturar|ganhar)\b/],
  ['saiu', /\b(?:a|pra|para) pagar\b|\b(?:vai|vao|deve|devem) sair\b|\b(?:vou|vamos|tenho que|temos que|preciso|precisamos) (?:pagar|gastar)\b|\b(?:contas?|boletos?|despesas?)\b.*\bvenc(?:e|em|er|erao?)\b|\bo que vence\b/],
  ['deve', /\b(dev\w+|atrasad\w+|vencid\w+|nao pag\w+|inadimpl\w+|receber)\b/],
  ['confirmar', /\b(confirm\w+)\b/],
  ['atendidos', /\bcomo (?:foi|foram)\b|\b(?:veio|vieram)\b(?<!\bnao (?:veio|vieram))/],
  ['faltou', /\b(falt(ou|aram|as?|osos?)|nao veio|nao vieram)\b/],
  ['acabando', /\b(acab\w+|estoque|repor|comprar|vencendo)\b/],
  ['esperando', /\b(esper\w+|recepcao|na sala|chegou|chegaram)\b/],
  ['saiu', /\b(sai\w*|gast\w+|despesas?|pagamos|paguei)\b/],
  ['entrou', /\b(entr(ou|aram|a|adas?)|faturam\w*|fatur\w+|recebemos|recebi|recebeu|ganh\w+|caixa|dinheiro)\b/],
  ['atendidos', /\b(atend\w+|pacientes?|consultas?|pessoas?)\b/],
  ['quem_vem', /\b(vem|marcad\w+|agenda|horarios?)\b|\b(?:o que|que) (?:e que )?(?:eu )?(?:tenho|temos)\b(?! que\b)|\b(?:tenho|temos) (?:alguem|gente|consultas?|sessao|sessoes|visitas?)\b/],
];
/** Fala do que já foi: o verbo no passado, "passada", ou o que só se conta depois de acontecer. */
const JA_FOI = /\b(?:passad[ao]s?|ultim[ao]s?|entrou|entraram|saiu|sairam|faltou|faltaram|faltas?|faltos[oa]s?|veio|vieram|apareceu|atendi|atendemos|atendeu|atenderam|atendid[ao]s?|fiz|fizemos|fez|fizeram|foi|foram|recebi|recebemos|recebeu|receberam|gastei|gastamos|gastou|paguei|pagamos|pagou|pagaram|faturei|faturamos|faturou|faturamento|caixa|ganhei|ganhamos|ganhou|cheg(?:ou|aram)|tive|teve|tivemos|desmarc(?:ou|aram)|cancel(?:ou|aram)|estava|estavam|tinha|tinham|houve|deu|valeu)\b/;
/** Fala do que vai ser. Sozinho, "quantos pacientes hoje" pergunta pelo que já aconteceu no dia. */
const VAI_SER = /\b(?:tem|temos|tenho|vem|vou|vai|vao|vamos|marcad\w+|atendo|atende|atendem|que vem|proxim[ao]s?)\b/;
const D7 = SEMANA.map(semAcento).join('|');
/** Lado para onde a pergunta olha quando o dia pode ser dos dois: sem verbo no passado, é o que vem. */
function paraFrente(tema: Tema, t: string): boolean {
  if (/\b(?:que vem|proxim[ao])\b/.test(t)) return true;
  if (tema === 'faltou' || tema === 'valeu' || tema === 'deve') return false;
  if (new RegExp(`\\b(?:${D7}|semana|mes)(?: feira)? passad[ao]\\b`).test(t)) return false;
  return tema === 'livre' || tema === 'confirmar' || !JA_FOI.test(t);
}


const fimDoMes = (a: number, m: number): Dia => new Date(Date.UTC(a, m + 1, 0)).toISOString().slice(0, 10);
const inicioDoMes = (a: number, m: number): Dia => new Date(Date.UTC(a, m, 1)).toISOString().slice(0, 10);

const NOMES = MESES.map(semAcento);
const DATA = /\b(\d{1,2})\/(\d{1,2})(?:\/(\d{4}|\d{2}))?(?![\d/])/;
const POR_EXTENSO = new RegExp(`\\b(\\d{1,2})[ºo]? de (${NOMES.join('|')})(?:(?: de |/| )(\\d{4}))?\\b`);
const MES = new RegExp(`\\b(?:de )?(${NOMES.join('|')})(?:(?: de |/| )(\\d{4}))?\\b`);

/**
 * O dia que a pessoa escreveu. Com o ano, é aquele ano. Sem o ano, é o mais perto de hoje para o lado que a pergunta
 * olha: o dinheiro para trás, a agenda para a frente. Assim 28/12 perguntado em janeiro é o de dezembro que passou.
 */
function diaEscrito(t: string, hoje: Dia, frente: boolean): Dia | null {
  const [x, y] = [DATA.exec(t), POR_EXTENSO.exec(t)];
  const so = x || y ? null : /\bdia (\d{1,2})[ºo]?(?![\d/:])/.exec(t);
  const [n, mes, a] = x ? [x[1], Number(x[2]) - 1, x[3]] : y ? [y[1], NOMES.indexOf(y[2]!), y[3]] : [so?.[1], null, undefined];
  if (!n || (mes !== null && (mes < 0 || mes > 11))) return null;
  const [anoHoje, mesHoje] = [Number(hoje.slice(0, 4)), Number(hoje.slice(5, 7)) - 1];
  const monta = (ano: number, m: number): Dia | null => {
    const dia = `${inicioDoMes(ano, m).slice(0, 8)}${n.padStart(2, '0')}`;
    return Number(n) >= 1 && dia <= fimDoMes(ano, m) ? dia : null;
  };
  if (a && mes !== null) return monta(Number(a) < 100 ? 2000 + Number(a) : Number(a), mes);
  // Oito passos alcançam o 29 de fevereiro mais longe, e o dia 31 no mês que o tem.
  for (let i = 0; i <= 8; i++) {
    const k = frente ? i : -i;
    const d = mes === null ? monta(anoHoje, mesHoje + k) : monta(anoHoje + k, mes);
    if (d && (frente ? d >= hoje : d <= hoje)) return d;
  }
  return null;
}

/** O mês por nome ou por número com o ano, `12/2026`. */
function mesEscrito(t: string): { mes: number; ano: number | null } | null {
  const n = /\b(\d{1,2})\/(\d{4})\b/.exec(t);
  if (n && Number(n[1]) >= 1 && Number(n[1]) <= 12) return { mes: Number(n[1]) - 1, ano: Number(n[2]) };
  const m = MES.exec(t);
  return m && { mes: NOMES.indexOf(m[1]!), ano: m[2] ? Number(m[2]) : null };
}

/** Os dias da semana que a frase diz, na ordem. "Segunda via" e "terça parte" não são dias. */
const diasDitos = (t: string): number[] => [...new Set([...t.matchAll(new RegExp(`\\b(${D7})s?\\b(?! (?:via|parte|dose|parcela|vez|opiniao|chamada))`, 'g'))].map((m) => D7.split('|').indexOf(m[1]!)))];
const SEGUIDOS = new RegExp(`\\b(?:${D7})(?: feira)? (?:a|ate|ate a) (?:${D7})\\b`);
/** `frente`: "segunda" é a que vem. Para trás, é a que passou. */
function quando(t: string, hoje: Dia, frente: boolean, doMes: boolean): Quando {
  const um = (d: Dia, diz = diaFalado(d, hoje)): Quando => ({ de: d, ate: d, diz });
  if (/\banteontem\b/.test(t)) return um(somaDias(hoje, -2), 'anteontem');
  if (/\bontem\b/.test(t)) return um(somaDias(hoje, -1), 'ontem');
  if (/\bdepois de amanha\b/.test(t)) return um(somaDias(hoje, 2), 'depois de amanhã');
  if (/\bamanha\b/.test(t)) return um(somaDias(hoje, 1), 'amanhã');
  if (/\b(hoje|agora)\b/.test(t)) return um(hoje, 'hoje');
  const s = segunda(hoje);
  const naSemana = (d: Dia): Quando => um(d, `${[0, 6].includes(diaDaSemana(d)) ? 'no' : 'na'} ${SEMANA[diaDaSemana(d)]}, ${diaCurto(d)}`);
  const dias = diasDitos(t), semana = /\b(?:semana|ultima semana) (?:passada|anterior)\b|\bultima semana\b/.test(t) ? -7 : /\b(?:semana que vem|proxima semana)\b/.test(t) ? 7 : /\bsemana\b/.test(t) && !/\bfi(?:m|nal) de semana\b/.test(t) ? 0 : null;
  // "Quinta da semana que vem": a semana está dita, e o dia é dela.
  if (dias[0] !== undefined && semana !== null) return naSemana(somaDias(s, semana + ((dias[0] + 6) % 7)));
  const n = /\b(proxim[oa]s|ultim[oa]s) (\d{1,2}) dias\b/.exec(t);
  if (n) return n[1]!.startsWith('p') ? { de: hoje, ate: somaDias(hoje, Number(n[2]) - 1), diz: `nos próximos ${n[2]} dias` } : { de: somaDias(hoje, -Number(n[2])), ate: somaDias(hoje, -1), diz: `nos últimos ${n[2]} dias` };
  const daqui = /\b(?:daqui a|em) (\d{1,3}) (dias?|semanas?)\b/.exec(t);
  if (daqui) return um(somaDias(hoje, Number(daqui[1]) * (daqui[2]!.startsWith('s') ? 7 : 1)));
  if (/\bfi(?:m|nal) de semana\b/.test(t)) {
    const sab = somaDias(s, 5 + (/\bpassado\b/.test(t) || (!frente && hoje < somaDias(s, 5)) ? -7 : /\bque vem\b/.test(t) && hoje >= somaDias(s, 5) ? 7 : 0));
    return { de: sab, ate: somaDias(sab, 1), diz: 'no fim de semana' };
  }
  if (/\bsemana (passada|anterior)\b/.test(t)) return { de: somaDias(s, -7), ate: somaDias(s, -1), diz: 'na semana passada' };
  if (/\b(semana que vem|proxima semana)\b/.test(t)) return { de: somaDias(s, 7), ate: somaDias(s, 13), diz: 'na semana que vem' };
  if (/\bsemana\b/.test(t)) return { de: s, ate: somaDias(s, 6), diz: 'nesta semana' };
  const [ano, mes] = [Number(hoje.slice(0, 4)), Number(hoje.slice(5, 7)) - 1];
  if (/\bmes (passado|anterior)\b/.test(t)) return { de: inicioDoMes(ano, mes - 1), ate: fimDoMes(ano, mes - 1), diz: `em ${MESES[(mes + 11) % 12]}` };
  if (/\bmes que vem\b|\bproximo mes\b/.test(t)) return { de: inicioDoMes(ano, mes + 1), ate: fimDoMes(ano, mes + 1), diz: `em ${MESES[(mes + 1) % 12]}${mes === 11 ? ` de ${ano + 1}` : ''}` };
  if (/\bmes\b/.test(t)) return { de: inicioDoMes(ano, mes), ate: fimDoMes(ano, mes), diz: 'neste mês' };
  const semDia = doMes ? { de: inicioDoMes(ano, mes), ate: fimDoMes(ano, mes), diz: 'neste mês' } : um(hoje, 'hoje');
  const d = diaEscrito(t, hoje, frente);
  if (d) return um(d, `em ${d.startsWith(`${ano}`) ? diaCurto(d) : diaCheio(d)}`);
  const m = mesEscrito(t);
  if (m) {
    const a = m.ano ?? (frente ? (m.mes < mes ? ano + 1 : ano) : m.mes > mes ? ano - 1 : ano);
    return { de: inicioDoMes(a, m.mes), ate: fimDoMes(a, m.mes), diz: a === ano ? `em ${MESES[m.mes]}` : `em ${MESES[m.mes]} de ${a}` };
  }
  if (dias.length) {
    const d = somaDias(hoje, frente ? (dias[0]! - diaDaSemana(hoje) + 7) % 7 || 7 : -((diaDaSemana(hoje) - dias[0]! + 7) % 7 || 7));
    // "De segunda a quarta": os dias seguidos, do primeiro ao último.
    if (dias.length === 2 && SEGUIDOS.test(t)) {
      const ate = somaDias(d, (dias[1]! - dias[0]! + 7) % 7);
      return { de: d, ate, diz: `de ${SEMANA[dias[0]!]}, ${diaCurto(d)}, a ${SEMANA[dias[1]!]}, ${diaCurto(ate)}` };
    }
    return naSemana(d);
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
  if (/\b(?:manha|cedo)\b/.test(t)) return { de: 0, ate: 720, diz: 'de manhã' };
  return null;
}

const DE_QUEM_FALA = /\b(?:eu|atendo|atendi|tenho|fiz|minhas?|meus?|comigo|vou atender)\b/;
/** O que vem depois de "da", "com" e "a" e não é nome de quem atende. */
const NAO_E_NOME = new RegExp(`^(?:${D7}|${NOMES.join('|')}|semana|mes|ano|dia|hoje|amanha|ontem|anteontem|manha|tarde|noite|estoque|caixa|agenda|agora|consultas?|sessao|sessoes|horarios?|pacientes?|clinica|equipe|gente|para|pra|que|quem|qual|silvea|pena|toda?|todos|convenios?|particular|confirm\\w*|cheg\\w*|marca\\w*|encaix\\w*|atend\\w*|receber|pagar|vir|ver|pix|cartao|dinheiro|credito|debito|boleto|proxim\\w+|sala|casa|recepcao|tem|vai|deve|foi|esta|dra?|enf|doutora?|aluguel|luz|agua|material|salarios?|impostos?)$`);
/** "Da Dra. Marina", "com o Davi", "a Marina tem": de quem é a agenda de que se fala. */
function deQuemAtende(t: string): string {
  const v = [/\b(?:dra?|enf|doutora?) ([a-z]{3,})\b/g, /\b(?:da|do|de|com)(?: [oa])? ([a-z]{3,})\b/g, /\b(?:a|o) ([a-z]{3,})(?: [a-z]{3,})?(?= (?:tem|atende|atendeu|vai|faltou|teve|fez)\b)/g, /\b(?:tem|teve|fez|atende|atendeu) (?:a|o) ([a-z]{3,})\b/g];
  return v.flatMap((r) => [...t.matchAll(r)].map((m) => m[1]!)).find((w) => !NAO_E_NOME.test(w)) ?? '';
}
const COMUM = 'quem|qual|quais|quant[oa]s?|quando|onde|como|que|o que|ninguem|alguem|todo|toda|todos|tudo|tem|ha|ja|eu|nos|a gente|agenda|caixa|dinheiro|lista|resumo|mostra|ver|ve|me|hoje|amanha|ontem|falt\\w+|horarios?|consultas?|pacientes?|pessoas?|proxim[oa]s?|a? ?silvea|valeu';
const AFIRMA = new RegExp(`^(?!(?:${COMUM})\\b)(?:(?:a|o|dona|seu|sr|sra) )?(?!(?:${COMUM})\\b)[a-z]+(?: (?!(?:${COMUM})\\b)[a-z]+){0,4}? (?:ja |nao |ainda |so |acabou de |ta |esta )*(?:falt(?:ou|ando)|cheg(?:ou|ar|ando)|confirm(?:ou|ad[ao]|ando)|pagou|deve|devia|esper(?:a|ou|ando)|veio|vem|apareceu|desmarcou|cancelou|remarcou|entrou|saiu|aqui|na (?:recepcao|sala))\\b|^(?:ja )?(?:chegou|faltou|confirmou|pagou|veio) (?:a|o|dona|seu) (?!(?:${COMUM})\\b)[a-z]+`);
/** "A Ângela faltou" conta, e não pergunta: responder com a lista de faltas parece que foi anotado. Com "?" volta a ser pergunta. */
const afirma = (texto: string, t: string): boolean => !texto.includes('?') && AFIRMA.test(t);

/** As palavras que a resposta já levou em conta, ou que não mudam nada nela. */
const LIDAS = new RegExp(`^(?:${D7}|${NOMES.join('|')}|feira|passad[ao]s?|anterior|semana|mes|dias?|hoje|agora|amanha|ontem|anteontem|depois|antes|partir|manha|tarde|noite|cedo|quem|qual|quais|quant[oa]s?|quando|onde|como|que|foi|foram|esta|estao|sao|tem|tenho|temos|teve|tive|vai|vao|vou|vamos|vem|veio|vieram|tivemos|tiveram|vamos|nao|ainda|ja|falt\\w+|cheg\\w+|vir|virem|confirm\\w+|atend\\w+|pacientes?|consultas?|sessao|sessoes|pessoas?|gente|clientes?|animais|agenda|marcad\\w+|marcar|agendar|encaix\\w+|horarios?|horas?|livres?|vag[ao]s?|proxim[ao]s?|cabe|espaco|entr\\w+|sai\\w*|receb\\w+|pag\\w+|gast\\w+|despesas?|contas?|boletos?|venc\\w+|dev\\w+|atrasad\\w+|inadimpl\\w+|fatur\\w+|ganh\\w+|dinheiro|caixa|valor|total|soma|movimento|desmarc\\w+|cancel\\w+|eu|meus?|minhas?|comigo|fiz|fizemos|fez|nos|nosso|nossa|era|eram|deste|dessa|desta|desse|exato|certo|hein|bom|para|pra|com|sem|dos?|das?|nas?|nesta|neste|nessa|nesse|esta|este|essa|esse|uma?|ate|mostr\\w+|me|ver|diz\\w*|fala|lista|resumo|sobrou|teria|consegu\\w+|consigo|posso|quero|pode|ter|algum|alguma|alguem|todo|todos|mais|fica\\w*|ser|houve|deu|dra?|enf|doutora?|favor|silvea|previst\\w+|falando|cada|tudo|aqui|clinica|equipe|estoque|acab\\w+|repor|comprar|materia\\w*|esper\\w+|recepcao|sala|primeir[ao]|ultim[ao]s?|lembr\\w+|seu|sua|uns|umas|aos?|pelo|pela|tinha|tinham|estava|estavam)$`);
/** Conta que o sistema não faz: comparar, tirar média, dizer o porquê. As palavras são comuns e, soltas, passariam por lidas. */
const OUTRA_CONTA = /\b(?:compar\w+|(?:mais|menos|maior|menor) (?:que|do que)|media|diferenca|por ?que|porcentagem|percentual|quem mais|qual (?:dia|mes|servico) (?:mais|menos))\b/;
/** O que só a agenda sabe separar: de quem é e a parte do dia. */
export const NAO_SEPARA = new Set<Tema>(['entrou', 'saiu', 'deve', 'acabando', 'valeu']);
function naoLido(t: string, p: Pedido): string {
  const conta = OUTRA_CONTA.exec(t)?.[0] ?? '';
  if (conta) return conta;
  // Na vaga o serviço faz parte da conta, e quem responde sabe qual é. No que espera, falta ou valeu, não há o que recortar.
  if (['livre', 'esperando', 'acabando', 'valeu', 'proximo', 'repasse'].includes(p.tema)) return '';
  const [, outro] = diasDitos(t), so = NAO_SEPARA.has(p.tema);
  return [...new Set([...(so && p.quem ? [p.quem] : []), ...(so && p.turno ? [p.turno.diz] : []), ...(p.tema === 'deve' && !p.aberto && p.quando.diz !== 'hoje' ? [p.quando.diz] : []), ...(outro !== undefined && p.quando.de === p.quando.ate ? [SEMANA[outro]!] : []), ...t.split(/[^a-z]+/).filter((w) => w.length > 2 && w !== p.quem && !LIDAS.test(w) && !(p.formas && /^(?:pix|cartao|credito|debito|boleto|transferencia|vivo)$/.test(w)))])].join(' ');
}

export function entende(texto: string, hoje: Dia): Pedido | null {
  const t = semAcento(porInteiro(texto)).replace(/[?!.,]/g, ' ').replace(/\s+/g, ' ').trim();
  const solto = { quando: { de: hoje, ate: hoje, diz: 'hoje' }, quem: '', turno: null, aberto: true, texto: t };
  const dela = t.replace(/\bdel([ae])\b/g, 'd$1 el$1');
  const conta = texto.includes('?') ? null : contaAlergia(dela);
  if (conta) return { tema: 'pessoa', ...solto, pessoa: conta };
  const remedio = deRemedio(dela);
  if (remedio) return { tema: 'remedio', ...solto, remedio };
  const pessoa = dePessoa(dela, texto.includes('?'));
  if (pessoa) return { tema: 'pessoa', ...solto, ...(pessoa.quer === 'pagou' && { quando: quando(t, hoje, false, false), aberto: !/\bpagou .*[a-z]/.test(t) }), pessoa };
  if (AUTORIA.test(t)) return null;
  if (afirma(texto, t)) return null;
  const tema = TEMAS.find(([, r]) => r.test(t))?.[0];
  if (!tema) return null;
  const frente = paraFrente(tema, t);
  const q = quando(t, hoje, frente, tema === 'valeu' || tema === 'repasse');
  const quem = deQuemAtende(t), eu = DE_QUEM_FALA.test(t) && !quem && ['confirmar', 'faltou', 'atendidos', 'livre', 'quem_vem', 'proximo', 'repasse'].includes(tema);
  // Quem ainda vem é da agenda marcada, e quem já veio, dos atendimentos feitos.
  const vem = tema === 'atendidos' && q.ate >= hoje && !JA_FOI.test(t) && (q.de > hoje || VAI_SER.test(t));
  const formas = tema === 'entrou' ? FORMAS.find(([r]) => r.test(t))?.[1] : undefined;
  const p: Pedido = { tema: vem ? 'quem_vem' : tema, quando: q, quem, turno: turno(t), aberto: q.diz === 'hoje' && !/\b(hoje|agora)\b/.test(t), texto: t, ...(eu && { eu }), ...(tema === 'proximo' && CHAMA.test(t) && { chama: true as const }), ...(tema === 'entrou' && /\bfalt\w+/.test(t) && { falta: true as const }), ...(formas && { formas }), ...(tema === 'faltou' && DESMARCOU.test(t) && { desmarcou: true as const }) };
  const sobrou = naoLido(t, p);
  return { ...p, ...(sobrou && { sobrou }) };
}
