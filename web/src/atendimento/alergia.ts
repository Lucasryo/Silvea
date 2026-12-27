import { sessao } from '../nucleo/sessao.svelte';
import { diaFalado, partes } from '../nucleo/tempo';
import type { Perguntada } from '../nucleo/tipos';

/** "Perguntado hoje por Marina": a resposta com quem ouviu e quando, para a próxima pessoa saber se pergunta de novo. */
export const naoTem = (p: Perguntada): string => `Perguntado ${diaFalado(partes(p.em, sessao.fuso).dia, sessao.hoje)} por ${p.por}`;
/** Alergia protege a pessoa em qualquer cadeira: registra quem atende, em toda profissão, e a enfermagem. */
export const registraAlergia = (): boolean => sessao.pode('EditarProntuario') || sessao.pode('ChecarInfusao');
/** Enfermagem e auxiliar: registram sinais, peso e triagem, e não escrevem no prontuário. */
export const soCuida = (): boolean => sessao.pode('ChecarInfusao') && sessao.pode('VerProntuario') && !sessao.pode('EditarProntuario');
