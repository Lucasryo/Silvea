import { semAcento } from '../nucleo/texto';
import { diaDaSemana, hora, instante, MESES, segunda, SEMANA, somaDias } from '../nucleo/tempo';
import type { Dia, Instante } from '../nucleo/tipos';

export interface Anotado {
  texto: string;
  prazo: Instante | null;
  /** O que o prazo tem e a frase não disse: a hora, o dia, ou um dia que dá para ler de dois jeitos. Vazio é prazo lido por inteiro. */
  falta: string;
}
const NOMES = ['domingo', 'segunda', 'terca', 'quarta', 'quinta', 'sexta', 'sabado'];
const D7 = NOMES.join('|'), MES = MESES.map(semAcento);

/** "Marcar a Nair sexta às 10": o dia é o da consulta, e não o prazo da tarefa. "Até sexta" continua sendo prazo. */
const DE_CONSULTA = /^ (?:(?:(?:pedir|falar|avisar|lembrar) (?:para |pra |de )?(?:a |o )?(?:[a-z]+ )?(?:para |pra |de )?)?)(?:(?:re|des)?marc(?:a|ar|que|acao)|(?:re)?agend(?:a|ar|e)|encaix(?:a|ar|e)) /;

/**
 * Lê "ligar para Nair às 15h" ou "pedir luva amanhã" e separa o que fazer do prazo. O que não entende fica no texto.
 * Só dia, sem hora, vence às 18:00. Hora que já passou hoje vale para amanhã. Dia da semana é o próximo, e o que a
 * frase não disse volta em `falta`: quem guarda sozinho só guarda o prazo que foi dito inteiro.
 */
export function anotado(cru: string, hoje: Dia, minuto: number, fuso: string): Anotado {
  let texto = ` ${cru.trim().replace(/\s+/g, ' ')} `;
  const liso = semAcento(texto);
  if (DE_CONSULTA.test(liso) && !/ ate (?:as?|o|amanha|hoje|depois|dia|domingo|segunda|terca|quarta|quinta|sexta|sabado|\d)/.test(liso)) return { texto: texto.trim(), prazo: null, falta: '' };
  let dia: Dia | null = null;
  let min: number | null = null;
  let duvida = '', parte = 0;
  // Procura sem acento, corta no original: as duas versões têm o mesmo tamanho.
  const tira = (r: RegExp, usa: (m: RegExpExecArray) => boolean): void => {
    const m = r.exec(semAcento(texto.normalize('NFC')).padEnd(texto.length));
    if (m && usa(m)) texto = `${texto.slice(0, m.index)} ${texto.slice(m.index + m[0].length)}`;
  };
  tira(/ (?:daqui a|daqui|em|dentro de) (?:(\d{1,3}) ?(min|minutos?|h|horas?)|(meia hora|uma hora(?: e meia)?))(?= |,|\.)/, (m) => {
    const t = minuto + (m[3] ? (m[3] === 'meia hora' ? 30 : m[3].endsWith('meia') ? 90 : 60) : Number(m[1]) * (m[2]!.startsWith('h') ? 60 : 1));
    dia = somaDias(hoje, Math.floor(t / 1440));
    min = t % 1440;
    return true;
  });
  tira(/ (?:daqui a|daqui|em|dentro de) (uma?|\d{1,3}) (dias?|semanas?|mes(?:es)?)(?= |,|\.)/, (m) => {
    const n = (m[1]!.startsWith('u') ? 1 : Number(m[1])) * (m[2]!.startsWith('d') ? 1 : m[2]!.startsWith('s') ? 7 : 30);
    if (!n || n > 730) return false;
    dia = somaDias(hoje, n);
    return true;
  });
  if (min === null) tira(/ (?:as?|ao?|ate o) meio[- ]dia( e meia)?(?= |,|\.)/, (m) => ((min = m[1] ? 750 : 720), true));
  if (min === null) {
    tira(/ (?:as|ate as|a|ate) (\d{1,2})(?::(\d\d)|h(\d\d)?)?(?: horas?)?( e meia| e 15)?(?: (?:d[ae]|a|pela) (manha|tarde|noite))?(?= |,|\.)| (\d{1,2})(?::(\d\d)|h(\d\d)?)(?: (?:d[ae]|a|pela) (manha|tarde|noite))?(?= |,|\.)/, (m) => {
      const h = Number(m[1] ?? m[6]), do_ = m[5] ?? m[9];
      const mm = m[4] ? (m[4] === ' e 15' ? 15 : 30) : Number(m[2] ?? m[3] ?? m[7] ?? m[8] ?? 0);
      if (h > 23 || mm > 59) return false;
      // "Às 3" numa clínica é da tarde, e volta para conferir. "3 da tarde" não deixa dúvida.
      const tarde = do_ ? do_ !== 'manha' && h < 12 : h >= 1 && h <= 6 && !/^ 0/.test(m[0].replace(/^ (?:as|ate as|a|ate)/, ''));
      min = (tarde ? h + 12 : h) * 60 + mm;
      if (tarde && !do_) duvida = `entendi ${hora(min)}`;
      return true;
    });
  }
  // "Terça de manhã": a parte do dia não é a hora, mas diz perto de quando.
  if (min === null) {
    tira(/ (?:(?:de |pela |na |bem )(cedo|manha)|(?<= (?:amanha|hoje|segunda|terca|quarta|quinta|sexta|sabado) )(cedo)|(?:de |a |pela |na )(tarde|tardinha)|(?:de |a |na )(noite))(?= |,|\.)/, (m) => {
      parte = m[1] || m[2] ? 480 : m[3] ? 840 : 1140;
      return true;
    });
  }
  tira(/ (?:(?:ate|para|pra) )?(depois de amanha|amanha|hoje)(?= |,|\.)/, (m) => {
    dia = somaDias(hoje, m[1] === 'hoje' ? 0 : m[1] === 'amanha' ? 1 : 2);
    return true;
  });
  // "Dia 10", "10/01", "10 de janeiro": o próximo que ainda vem. O que não existe no calendário continua no texto.
  const doMes = (n: number, mes: number | null, ano: number | null): boolean => {
    for (let i = 0; i < 13; i++) {
      const d = new Date(Date.UTC(ano ?? Number(hoje.slice(0, 4)) + (mes ? i : 0), mes ? mes - 1 : Number(hoje.slice(5, 7)) - 1 + i, n));
      const q = d.toISOString().slice(0, 10);
      if (d.getUTCDate() === n && (q >= hoje || ano)) return (dia = q), true;
      if (ano) return false;
    }
    return false;
  };
  if (!dia) tira(/ (?:(?:n?o|ate|ate o|para o|pro|em) )?(?:dia )?(\d{1,2})\/(\d{1,2})(?:\/(\d{4}|\d{2}))?(?= |,|\.)/, (m) => Number(m[2]) >= 1 && Number(m[2]) <= 12 && doMes(Number(m[1]), Number(m[2]), m[3] ? Number(m[3].padStart(4, '20')) : null));
  if (!dia) tira(new RegExp(` (?:(?:n?o|ate|ate o|para o|pro|em) )?(?:dia )?(\\d{1,2}) de (${MES.join('|')})(?= |,|\\.)`), (m) => doMes(Number(m[1]), MES.indexOf(m[2]!) + 1, null));
  if (!dia) tira(/ (?:(?:n?o|ate|ate o|para o|pro) )?dia (\d{1,2})(?= |,|\.)(?! (?:de|as|e) \d)/, (m) => doMes(Number(m[1]), null, null));
  if (!dia) {
    // "Os pacientes de segunda" e "a segunda via" falam de outra coisa, e ficam no texto.
    tira(new RegExp(`(?<! d[aeo]s?) (?:(?:n[ao]|ate|ate [ao]|para [ao]|para|pra|pro|ess[ea]|est[ea]|n?a proxima|proxima) )?(${D7})(?:-feira| feira)?( que vem| da semana que vem| da proxima semana)?(?= |,|\\.)(?! (?:passad|via|parte|dose|parcela|vez|opiniao|chamada|sessao|etapa))`), (m) => {
      const w = NOMES.indexOf(m[1]!);
      dia = m[2]?.includes('semana') ? somaDias(segunda(hoje), 7 + ((w + 6) % 7)) : somaDias(hoje, (w - diaDaSemana(hoje) + 7) % 7 || 7);
      if (m[2] === ' que vem' || w === diaDaSemana(hoje)) duvida = `${SEMANA[w]} pode ser esta ou a outra. Confira o dia`;
      return true;
    });
  }
  const limpo = texto.replace(/\s+/g, ' ').replace(/ ([,.])/g, '$1').trim().replace(/[,.]$/, '');
  if (dia === null && min === null) return { texto: limpo, prazo: null, falta: '' };
  const m = min ?? (parte || 1080);
  const d = dia ?? (m <= minuto ? somaDias(hoje, 1) : hoje);
  const falta = [dia === null && `o dia: entendi ${d === hoje ? 'hoje' : 'amanhã'}`, min === null && `a hora: pus ${hora(m)}`].filter(Boolean).join(', nem ');
  return { texto: limpo ? limpo[0]!.toUpperCase() + limpo.slice(1) : limpo, prazo: instante(d, m, fuso), falta: falta ? `Você não disse ${falta}.` : duvida ? `${duvida[0]!.toUpperCase()}${duvida.slice(1)}.` : '' };
}
