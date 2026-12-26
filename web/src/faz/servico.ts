import { semAcento } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';
import { faz } from './especialidade';

/**
 * Qual serviço a frase pediu. "Consulta de gastro" pode ser "Gastroenterologia, primeira consulta" no cadastro, e
 * o preço muda de um para outro. Um só: é ele. Mais de um: a tela pergunta. Nenhum: a frase não disse.
 */
export interface Servico { id: Id; nome: string; especialidade?: string | null | undefined }
const COMUNS = /\b(?:consulta|retorno|sessao|exame|avaliacao|procedimento|cirurgia)\b/g;

export function servicosDa(frase: string, lista: Servico[], dito?: Id, area?: string): Servico[] {
  const certo = lista.find((t) => t.id === dito);
  if (area) {
    const da = lista.filter((t) => faz(area, [t.especialidade ?? '', t.nome]));
    if (certo && da.includes(certo)) return [certo];
    if (da.length) {
      // Consulta e endoscopia são de gastro: a palavra comum da frase separa uma da outra.
      const comuns: string[] = semAcento(frase).match(COMUNS) ?? [];
      const perto = da.filter((t) => comuns.some((w) => semAcento(t.nome).includes(w)));
      return perto.length ? perto : da;
    }
  }
  if (certo) return [certo];
  if (dito) return [];
  const comuns: string[] = semAcento(frase).match(COMUNS) ?? [];
  return lista.filter((t) => comuns.some((w) => semAcento(t.nome).includes(w)));
}
