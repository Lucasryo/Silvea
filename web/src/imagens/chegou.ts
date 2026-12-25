import { le } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { chegouAgora, tipoDe } from './regra';
import type { Curto, DoPaciente } from './tipos';

const FEM = new Set(['CT', 'MR', 'MG', 'ES', 'PX', 'OT', 'XC', 'NM', 'OCT']);
/** "Chegou o ultrassom de agora". O fato, com o nome que se fala. */
export const diz = (e: Pick<Curto, 'modalidade'>): string => `Chegou ${FEM.has(e.modalidade ?? '') ? 'a' : 'o'} ${tipoDe(e.modalidade).toLowerCase()} de agora.`;

const ditos = new Set<string>();
/** O aparelho manda imagem por imagem, e cada uma avisa. A pessoa ouve uma vez por exame. */
export async function confere(paciente: string, abre: (estudo: string) => void): Promise<void> {
  if (!sessao.tem('imagens') || !sessao.pode('VerProntuario')) return;
  const { estudos } = await le<DoPaciente>(`/pacientes/${paciente}/imagens`);
  const e = estudos.find((x) => chegouAgora(x.chegou_em, sessao.agora) && !ditos.has(x.id));
  if (!e) return;
  ditos.add(e.id);
  avisos.mostra(diz(e), () => abre(e.id), 'Abrir');
}
export const jaDito = (id: string): void => void ditos.add(id);
