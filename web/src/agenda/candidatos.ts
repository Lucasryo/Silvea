import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { partes, somaDias } from '../nucleo/tempo';
import type { AgendaResposta } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import { quemCabe, type Cabe } from './vaga';
import type { Aberta } from './vagas.svelte';

/** Quem pode ficar com a vaga, com as cinco semanas seguintes lidas agora: quem vem mais tarde pode adiantar. */
export async function quemServe(v: Aberta): Promise<Cabe[]> {
  const { dia } = partes(v.inicio, sessao.fuso);
  const r = await le<AgendaResposta>(`/agenda?de=${dia}&ate=${somaDias(dia, 35)}`).catch(() => ({ compromissos: [] }) as unknown as AgendaResposta);
  return quemCabe({ ...v, de: v.de.compromisso_id }, agenda.espera, r.compromissos, agenda.prof(v.profissional_id), sessao.hoje, sessao.fuso, sessao.agora);
}
