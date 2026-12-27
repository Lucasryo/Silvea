import { semAcento } from '../nucleo/texto';
import { diaDaSemana, instante, somaDias } from '../nucleo/tempo';
import type { Dia, Instante } from '../nucleo/tipos';

export interface Anotado { texto: string; prazo: Instante | null }
const NOMES = ['domingo', 'segunda', 'terca', 'quarta', 'quinta', 'sexta', 'sabado'];

/** "Marcar a Nair sexta às 10": o dia é o da consulta, e não o prazo da tarefa. "Até sexta" continua sendo prazo. */
const DE_CONSULTA = /^ (?:(?:(?:pedir|falar|avisar|lembrar) (?:para |pra |de )?(?:a |o )?(?:[a-z]+ )?(?:para |pra |de )?)?)(?:(?:re|des)?marc(?:a|ar|que|acao)|(?:re)?agend(?:a|ar|e)|encaix(?:a|ar|e)) /;

/**
 * Lê "ligar para Nair às 15h" ou "pedir luva amanhã" e separa o que fazer do prazo. O que não entende fica no texto.
 * Só dia, sem hora, vence às 18:00. Hora que já passou hoje vale para amanhã.
 */
export function anotado(cru: string, hoje: Dia, minuto: number, fuso: string): Anotado {
  let texto = ` ${cru.trim().replace(/\s+/g, ' ')} `;
  const liso = semAcento(texto);
  if (DE_CONSULTA.test(liso) && !/ ate (?:as?|o|amanha|hoje|depois|dia|domingo|segunda|terca|quarta|quinta|sexta|sabado|\d)/.test(liso)) return { texto: texto.trim(), prazo: null };
  let dia: Dia | null = null;
  let min: number | null = null;
  // Procura sem acento, corta no original: as duas versões têm o mesmo tamanho.
  const tira = (r: RegExp, usa: (m: RegExpExecArray) => boolean): void => {
    const m = r.exec(semAcento(texto.normalize('NFC')).padEnd(texto.length));
    if (m && usa(m)) texto = `${texto.slice(0, m.index)} ${texto.slice(m.index + m[0].length)}`;
  };
  tira(/ (?:daqui a|em) (\d{1,3}) ?(min|minutos?|h|horas?)(?= |,|\.)/, (m) => {
    const t = minuto + Number(m[1]) * (m[2]!.startsWith('h') ? 60 : 1);
    dia = somaDias(hoje, Math.floor(t / 1440));
    min = t % 1440;
    return true;
  });
  if (min === null) {
    tira(/ (?:as|ate as|a|ate) (\d{1,2})(?::(\d\d)|h(\d\d)?)?(?: horas?)?(?= |,|\.)| (\d{1,2})(?::(\d\d)|h(\d\d)?)(?= |,|\.)/, (m) => {
      const h = Number(m[1] ?? m[4]);
      const mm = Number(m[2] ?? m[3] ?? m[5] ?? m[6] ?? 0);
      if (h > 23 || mm > 59) return false;
      min = h * 60 + mm;
      return true;
    });
  }
  tira(/ (?:ate )?(depois de amanha|amanha|hoje)(?= |,|\.)/, (m) => {
    dia = somaDias(hoje, m[1] === 'hoje' ? 0 : m[1] === 'amanha' ? 1 : 2);
    return true;
  });
  if (!dia) {
    tira(/ (?:na|no|ate|ate a) (domingo|segunda|terca|quarta|quinta|sexta|sabado)(?:-feira)?(?= |,|\.)/, (m) => {
      dia = somaDias(hoje, (NOMES.indexOf(m[1]!) - diaDaSemana(hoje) + 7) % 7 || 7);
      return true;
    });
  }
  const limpo = texto.replace(/\s+/g, ' ').replace(/ ([,.])/g, '$1').trim().replace(/[,.]$/, '');
  if (dia === null && min === null) return { texto: limpo, prazo: null };
  const m = min ?? 1080;
  const d = dia ?? (m <= minuto ? somaDias(hoje, 1) : hoje);
  return { texto: limpo ? limpo[0]!.toUpperCase() + limpo.slice(1) : limpo, prazo: instante(d, m, fuso) };
}
