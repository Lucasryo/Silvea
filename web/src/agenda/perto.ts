import { busca, le } from '../nucleo/api';
import { partes, somaDias } from '../nucleo/tempo';
import type { Compromisso, Dia, Lista } from '../nucleo/tipos';
import type { VagaPerto } from './serie';
import { tresPerto } from './vaga';

/**
 * Três horários livres parecidos com o que a pessoa tinha, com a mesma pessoa e o mesmo tempo. A lista de vagas é curta:
 * com a agenda vazia, um pedido só mal passa de três dias. Pede de semana em semana, até um mês.
 */
export async function acha3(c: Compromisso, desde: Dia, fuso: string, mudando = false): Promise<VagaPerto[]> {
  const achou: VagaPerto[] = [];
  let dia = desde;
  for (let i = 0; i < 4 && new Set(achou.map((x) => partes(x.inicio, fuso).dia)).size < 4; i++) {
    const { itens } = await le<Lista<VagaPerto>>(`/agenda/vagas${busca({ profissional_id: c.profissional_id, tipo_id: c.tipo_id, de: dia, dias: 7, ...(mudando && { duracao_min: Math.round((Date.parse(c.fim) - Date.parse(c.inicio)) / 60_000), menos: c.id }) })}`).catch(() => ({ itens: [] as VagaPerto[] }));
    achou.push(...itens);
    dia = itens.length ? somaDias(partes(itens.at(-1)!.inicio, fuso).dia, 1) : somaDias(dia, 7);
  }
  return tresPerto(mudando ? achou.filter((x) => x.inicio !== c.inicio) : achou, c.inicio, fuso);
}
