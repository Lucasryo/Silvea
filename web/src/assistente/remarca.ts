import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { hora, instante, partes } from '../nucleo/tempo';
import type { Compromisso, Dia, Id } from '../nucleo/tipos';
import type { DoLote } from './conversa.svelte';
import type { MudaTodos } from './fala';

interface Vaga { inicio: string }
const min = (c: Pick<Compromisso, 'inicio'>): number => partes(c.inicio, sessao.fuso).min;
const dura = (c: Compromisso): number => Math.round((Date.parse(c.fim) - Date.parse(c.inicio)) / 60_000);

/**
 * "Remarca todos do Davi de amanhã para segunda": cada um na mesma hora, se ela está livre, e senão na livre mais perto.
 * Só propõe. Quem não coube volta à parte, e continua onde está. Dois do mesmo lote nunca ganham a mesma hora.
 */
export async function propoe(m: MudaTodos & { de: Dia; para: Dia }): Promise<{ vao: DoLote[]; nao: string[] }> {
  const g = await le<{ compromissos: Compromisso[] }>(`/agenda?de=${m.de}&ate=${m.de}`);
  const v = g.compromissos
    .filter((c) => (c.situacao === 'marcado' || c.situacao === 'confirmado') && (!m.prof || c.profissional_id === m.prof) && (!m.turno || (min(c) >= m.turno.de && min(c) < m.turno.ate)) && Date.parse(c.inicio) > sessao.agora)
    .sort((a, b) => a.inicio.localeCompare(b.inicio));
  const vagas = (c: Compromisso, minuto?: number): Promise<number[]> =>
    le<{ itens: Vaga[] }>(`/agenda/vagas?profissional_id=${c.profissional_id}&tipo_id=${c.tipo_id}&de=${m.para}&dias=1${minuto === undefined ? '' : `&minuto=${minuto}`}&menos=${c.id}`).then((r) => r.itens.map((x) => min(x)), () => []);
  const dados: { prof: Id; de: number; ate: number }[] = [];
  const cabe = (c: Compromisso, h: number): boolean => !dados.some((x) => x.prof === c.profissional_id && h < x.ate && h + dura(c) > x.de);
  const novo = new Map<Id, number>();
  const da = (c: Compromisso, h: number): void => {
    novo.set(c.id, h);
    dados.push({ prof: c.profissional_id, de: h, ate: h + dura(c) });
  };
  // Primeiro quem fica na própria hora; só depois os outros se encaixam no que sobrou.
  for (const c of v) if ((await vagas(c, min(c))).includes(min(c)) && cabe(c, min(c))) da(c, min(c));
  for (const c of v.filter((x) => !novo.has(x.id))) {
    const [h] = (await vagas(c)).filter((x) => cabe(c, x)).sort((a, b) => Math.abs(a - min(c)) - Math.abs(b - min(c)) || a - b);
    if (h !== undefined) da(c, h);
  }
  return {
    vao: v.filter((c) => novo.has(c.id)).map((c) => {
      const h = novo.get(c.id)!;
      return { id: c.id, quem: c.paciente, hora: h === min(c) ? `${hora(h)}, na mesma hora` : `${hora(min(c))} vira ${hora(h)}`, texto: '', muda: { c, inicio: instante(m.para, h, sessao.fuso) } };
    }),
    nao: v.filter((c) => !novo.has(c.id)).map((c) => `${c.paciente.nome}, ${hora(min(c))}`),
  };
}
