import { diaFalado, horaDe, partes } from '../nucleo/tempo';
import type { Compromisso, Dia, Id } from '../nucleo/tipos';
import { FEITO, type Casa, type Etapa } from '../primeiro/passos';

/** O primeiro horário de pé depois de hoje, só o de quem está olhando. */
export function proximoDe(l: Iterable<Compromisso>, hoje: Dia, meu: Id | null | undefined, fuso: string): Compromisso | null {
  let p: Compromisso | null = null;
  for (const c of l) if ((c.situacao === 'marcado' || c.situacao === 'confirmado') && (!meu || c.profissional_id === meu) && partes(c.inicio, fuso).dia > hoje && (!p || c.inicio < p.inicio)) p = c;
  return p;
}
/** O dia vazio em duas frases: como está hoje, e quando começa o próximo. */
export function dizLivre(o: { atendidos: number; /** Consultas que esta pessoa deixou abertas. */ abertas?: number; proximo: Compromisso | null; hoje: Dia; fuso: string }): { titulo: string; texto: string } {
  const p = o.proximo;
  const dia = p && diaFalado(partes(p.inicio, o.fuso).dia, o.hoje);
  return {
    titulo: o.abertas ? (o.abertas === 1 ? 'Falta encerrar uma consulta' : `Falta encerrar ${o.abertas} consultas`) : o.atendidos ? 'Você atendeu todo mundo de hoje' : 'Hoje está livre',
    texto: p && dia ? `${dia[0]!.toUpperCase()}${dia.slice(1)} começa às ${horaDe(p.inicio, o.fuso)}.` : 'Ninguém marcado nos próximos dias.',
  };
}
/** Só o que faz falta na hora de atender, assinar ou receber. Sala e planilha não seguram ninguém. */
const SEGURA: { v: Etapa; diz: string; feito: (c: Casa) => boolean }[] = [
  // Aqui basta alguém que atenda. No primeiro dia o passo da equipe pede mais gente, e isso não segura uma consulta.
  { v: 'equipe', diz: 'Falta dizer quem atende', feito: (c) => c.atendem.some((a) => a.ativo) },
  { v: 'precos', diz: 'Falta o preço do que você atende', feito: FEITO.precos },
  { v: 'dados', diz: 'Faltam os dados que saem no papel', feito: FEITO.dados },
];
/** `dita` é o que o cartão dos primeiros dias já cobra nesta mesma tela: a mesma falta não se diz duas vezes. */
export const oQueFalta = (c: Casa, dita: Etapa | null = null): { v: Etapa; diz: string } | null => SEGURA.find((e) => e.v !== dita && !e.feito(c)) ?? null;
