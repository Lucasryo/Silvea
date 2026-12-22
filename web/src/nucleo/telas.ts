import type { Component } from 'svelte';
import type { NomeIcone } from '../pecas/icones';
import { sessao } from './sessao.svelte';

/** As telas que existem. O menu só mostra o que está aqui e a pessoa pode ver. */
export interface Tela {
  raiz: string;
  nome: string;
  icone: NomeIcone;
  pode: () => boolean;
  /** Uma linha para o cartão do menu. */
  diz?: string;
  carrega: () => Promise<{ default: Component }>;
}
export const TELAS: Tela[] = [
  { raiz: 'agenda', nome: 'Agenda', icone: 'agenda', pode: () => sessao.pode('VerAgenda'), carrega: () => import('../telas/Agenda.svelte') },
  { raiz: 'atendimento', nome: 'Atendimento', icone: 'pessoa', pode: () => sessao.pode('VerProntuario'), carrega: () => import('../telas/Atendimento.svelte') },
  { raiz: 'receita', nome: 'Receitas', icone: 'receita', pode: () => sessao.pode('Prescrever'), carrega: () => import('../telas/Receita.svelte') },
  { raiz: 'documentos', nome: 'Documentos', icone: 'documento', diz: 'Atestado, exame, termo e o que o paciente respondeu pelo celular.', pode: () => sessao.pode('VerDocumentos'), carrega: () => import('../telas/Documentos.svelte') },
  { raiz: 'arcada', nome: 'Arcada', icone: 'dente', diz: 'A boca em 3D, os caminhos no próprio dente e o plano visita a visita.', pode: () => sessao.tem('arcada_3d') && sessao.pode('VerProntuario'), carrega: () => import('../telas/Arcada.svelte') },
  { raiz: 'infusao', nome: 'Infusão', icone: 'gotas', diz: 'A sala com cada bolsa no nível de agora, a folha e a checagem.', pode: () => sessao.tem('infusao') && sessao.pode('VerProntuario'), carrega: () => import('../telas/Infusao.svelte') },
  { raiz: 'modulos', nome: 'Módulos', icone: 'marca', pode: () => sessao.pode('ConfigurarModulos'), carrega: () => import('../telas/Modulos.svelte') },
];
