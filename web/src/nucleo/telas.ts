import type { Component } from 'svelte';
import type { NomeIcone } from '../pecas/icones';
import { sessao } from './sessao.svelte';

/** As telas que existem. O menu só mostra o que está aqui e a pessoa pode ver. */
export interface Tela {
  raiz: string;
  nome: string;
  icone: NomeIcone;
  pode: () => boolean;
  carrega: () => Promise<{ default: Component }>;
}
export const TELAS: Tela[] = [
  { raiz: 'agenda', nome: 'Agenda', icone: 'agenda', pode: () => sessao.pode('VerAgenda'), carrega: () => import('../telas/Agenda.svelte') },
  { raiz: 'atendimento', nome: 'Atendimento', icone: 'pessoa', pode: () => sessao.pode('VerProntuario'), carrega: () => import('../telas/Atendimento.svelte') },
  { raiz: 'receita', nome: 'Receitas', icone: 'receita', pode: () => sessao.pode('Prescrever'), carrega: () => import('../telas/Receita.svelte') },
  { raiz: 'modulos', nome: 'Módulos', icone: 'marca', pode: () => sessao.pode('ConfigurarModulos'), carrega: () => import('../telas/Modulos.svelte') },
];
