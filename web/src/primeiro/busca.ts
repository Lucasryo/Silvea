import type { FichaBase } from '../cadastro/campos';
import type { Horarios, PessoaDaEquipe } from '../gestao/tipos';
import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { somaDias } from '../nucleo/tempo';
import type { AgendaResposta, Compromisso, Lista, Paciente } from '../nucleo/tipos';
import { reto, type Tudo } from '../salas/catalogo';
import { comeco } from './chegada.svelte';
import type { Atende, Casa } from './passos';

/** O primeiro que está de pé, das duas semanas de antes às quatro da frente. */
export async function primeiroMarcado(): Promise<Compromisso | null> {
  const r = await le<AgendaResposta>(`/agenda?de=${somaDias(sessao.hoje, -13)}&ate=${somaDias(sessao.hoje, 28)}`);
  return r.compromissos.filter((c) => c.situacao !== 'cancelado').sort((a, b) => a.inicio.localeCompare(b.inicio))[0] ?? null;
}
export async function buscaCasa(): Promise<Casa> {
  const [dados, equipe, atendem, horarios, cat, pac, marcado] = await Promise.all([
    le<FichaBase>('/clinica/dados'),
    le<{ itens: PessoaDaEquipe[] }>('/equipe'),
    le<{ itens: Atende[] }>('/profissionais'),
    le<Horarios>('/horarios'),
    le<Tudo>('/agenda/catalogo'),
    le<Lista<Paciente>>('/pacientes'),
    primeiroMarcado(),
    comeco.olha(sessao.clinica!.id),
  ]);
  return { dados, equipe: equipe.itens, atendem: atendem.itens, horarios, salas: cat.salas.map(reto), tipos: cat.tipos, pacientes: pac.itens.length, mais: Boolean(pac.cursor), marcado, comecou: comeco.comecou === true, semRegistro: sessao.eu?.usuario.tem_conselho === false, respostas: comeco.v?.respondido ? comeco.v : null, convenio: Boolean(sessao.eu?.convenios) };
}
