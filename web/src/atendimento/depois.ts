import { busca, le } from '../nucleo/api';
import type { Id, Receita } from '../nucleo/tipos';

/** O que a janela do retorno escreve quando ele foi marcado ou pedido. */
const VOLTA = /(?<!\p{L})(?:Retorno|Próxima sessão) (?:marcad[oa]|sugerid[oa]|por volta de)(?!\p{L})/u;
/** O papel e o retorno que a consulta encerrada diz e ninguém fez. Encerrar não apaga o que se escreveu. */
export function ficouPorFazer<A extends { tipo: string; feito: boolean }>(l: A[], texto: string, viraPapel: (x: A) => boolean, temVolta: () => boolean): A[] {
  return l.filter((x) => !x.feito && (viraPapel(x) || (x.tipo === 'retorno' && !VOLTA.test(texto) && !temVolta())));
}

/** Uma receita já assinada que bate com alergia registrada depois dela. */
export interface Bateu { receita: Id; remedio: string; texto: string }
interface Conferido { paciente: null | { avisos: { id: string; texto: string }[] } }
/**
 * Alergia que chega depois da assinatura: cada remédio assinado é conferido de novo com a ficha, pela mesma regra da
 * receita. A alergia que já avisava ao assinar foi decidida e justificada ali, e não volta; outra, sim.
 */
export async function bateDepois(assinadas: Id[], paciente: Id): Promise<Bateu[]> {
  const receitas = await Promise.all(assinadas.map((id) => le<Receita>(`/receitas/${id}`)));
  const l = await Promise.all(receitas.filter((r) => r.situacao === 'assinada' && !r.cuidado).flatMap((r) => r.itens.map(async (i, n): Promise<Bateu | null> => {
    const qual = (id: string): string => id.split(':').slice(0, 2).join(':'), decidida = r.avisos.filter((a) => a.item === n && !a.geral).map((a) => qual(a.id));
    const c = await le<Conferido>(`/medicamentos/duvida${busca({ busca: i.nome.split(/\s+\d|,/)[0]!.trim(), paciente_id: paciente })}`);
    const a = c.paciente?.avisos.find((x) => x.id.startsWith('alergia:') && !decidida.includes(qual(x.id)));
    return a ? { receita: r.id, remedio: i.nome, texto: a.texto } : null;
  })));
  return l.filter((x) => x !== null);
}
