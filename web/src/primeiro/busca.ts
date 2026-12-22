import type { FichaBase } from '../cadastro/campos';
import type { Horarios, PessoaDaEquipe } from '../gestao/tipos';
import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { somaDias } from '../nucleo/tempo';
import type { AgendaResposta, Compromisso, Lista, Paciente, Procedimento } from '../nucleo/tipos';
import type { Atende, Casa } from './passos';

/** O primeiro que está de pé, das duas semanas de antes às quatro da frente. */
export async function primeiroMarcado(): Promise<Compromisso | null> {
  const r = await le<AgendaResposta>(`/agenda?de=${somaDias(sessao.hoje, -13)}&ate=${somaDias(sessao.hoje, 28)}`);
  return r.compromissos.filter((c) => c.situacao !== 'cancelado').sort((a, b) => a.inicio.localeCompare(b.inicio))[0] ?? null;
}
export async function buscaCasa(): Promise<Casa> {
  const [dados, equipe, atendem, horarios, precos, pac, marcado] = await Promise.all([
    le<FichaBase>('/clinica/dados'),
    le<{ itens: PessoaDaEquipe[] }>('/equipe'),
    le<{ itens: Atende[] }>('/profissionais'),
    le<Horarios>('/horarios'),
    le<Lista<Procedimento>>('/procedimentos'),
    le<Lista<Paciente>>('/pacientes'),
    primeiroMarcado(),
  ]);
  return { dados, equipe: equipe.itens, atendem: atendem.itens, horarios, precos: precos.itens, pacientes: pac.itens.length, mais: Boolean(pac.cursor), marcado };
}
