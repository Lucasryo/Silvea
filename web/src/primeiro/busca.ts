import type { FichaBase } from '../cadastro/campos';
import type { Horarios, PessoaDaEquipe } from '../gestao/tipos';
import { casa as areas } from '../areas/areas.svelte';
import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { somaDias } from '../nucleo/tempo';
import type { AgendaResposta, Compromisso, Lista, Paciente } from '../nucleo/tipos';
import { reto, type Tudo } from '../salas/catalogo';
import type { Atende, Casa } from './passos';

/** O primeiro que está de pé, das duas semanas de antes às quatro da frente. */
export async function primeiroMarcado(): Promise<Compromisso | null> {
  const r = await le<AgendaResposta>(`/agenda?de=${somaDias(sessao.hoje, -13)}&ate=${somaDias(sessao.hoje, 28)}`);
  return r.compromissos.filter((c) => c.situacao !== 'cancelado').sort((a, b) => a.inicio.localeCompare(b.inicio))[0] ?? null;
}
export async function buscaCasa(): Promise<Casa> {
  const [quais, dados, equipe, atendem, horarios, cat, pac, marcado] = await Promise.all([
    areas.busca(true),
    le<FichaBase>('/clinica/dados'),
    le<{ itens: PessoaDaEquipe[] }>('/equipe'),
    le<{ itens: Atende[] }>('/profissionais'),
    le<Horarios>('/horarios'),
    le<Tudo>('/agenda/catalogo'),
    le<Lista<Paciente>>('/pacientes'),
    primeiroMarcado(),
  ]);
  return { dados, equipe: equipe.itens, atendem: atendem.itens, horarios, salas: cat.salas.map(reto), tipos: cat.tipos, pacientes: pac.itens.length, mais: Boolean(pac.cursor), marcado, areas: quais.itens.filter((a) => a.escolhida).map((a) => a.nome) };
}
