import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { partes, somaDias } from '../nucleo/tempo';
import type { AgendaResposta } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import { livres } from './grade';
import { quemCabe, type Cabe } from './vaga';
import { faixaNoDia } from './visao.svelte';
import type { Aberta } from './vagas.svelte';

/** Quem pode ficar com a vaga, com as cinco semanas seguintes lidas agora: quem vem mais tarde pode adiantar. */
export async function quemServe(v: Aberta): Promise<Cabe[]> {
  const { dia, min } = partes(v.inicio, sessao.fuso);
  const r = await le<AgendaResposta>(`/agenda?de=${dia}&ate=${somaDias(dia, 35)}`).catch(() => ({ compromissos: [], bloqueios: [] }) as unknown as AgendaResposta);
  // O horário ao lado também pode estar livre: quem precisa de mais tempo do que quem saiu ainda cabe.
  const ocupa = [
    ...r.compromissos.filter((c) => c.situacao !== 'cancelado' && c.situacao !== 'faltou' && (c.profissional_id === v.profissional_id || (v.sala_id && c.sala_id === v.sala_id))),
    ...r.bloqueios.filter((b) => (!b.profissional_id && !b.sala_id) || b.profissional_id === v.profissional_id || (v.sala_id && b.sala_id === v.sala_id)),
  ].flatMap((x) => faixaNoDia(x.inicio, x.fim, dia, sessao.fuso) ?? []);
  const pedaco = livres(agenda.abertas(v.profissional_id, dia), ocupa).find((f) => f.de <= min && f.ate > min);
  return quemCabe({ ...v, de: v.de.compromisso_id, ...(pedaco && { livre_min: pedaco.ate - min }) }, agenda.espera, r.compromissos, agenda.prof(v.profissional_id), sessao.hoje, sessao.fuso, sessao.agora);
}
