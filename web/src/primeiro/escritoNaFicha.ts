import { le, pede } from '../nucleo/api';
import type { Id } from '../nucleo/tipos';

interface Solto { texto: string; fichas: number; sugestao: { id: Id; nome: string } | null }

/**
 * O convênio que veio só escrito na planilha passa a ser o da lista, quando o nome é o mesmo. Nome parecido continua em
 * Convênios, para alguém dizer. Devolve quantas fichas ligou.
 */
export async function ligaEscritos(): Promise<number> {
  const v = await le<{ itens: Solto[] }>('/convenios/a-vincular');
  let n = 0;
  for (const x of v.itens) {
    if (!x.sugestao) continue;
    for (let faltam = 1; faltam > 0;) {
      const r = await pede<{ quantas: number; faltam: number }>('POST', '/convenios/vincular', { texto: x.texto, convenio_id: x.sugestao.id });
      n += r.quantas;
      faltam = r.quantas ? r.faltam : 0;
    }
  }
  return n;
}
