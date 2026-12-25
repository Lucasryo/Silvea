/**
 * A capa de um pop-out: uma foto da natureza e, sobre ela, a miniatura do que vai acontecer.
 * Cada assunto tem a sua luz, para a pessoa reconhecer o lugar antes de ler. Serve a toda janela de criar,
 * configurar, concluir e explicar. Não vai em calendário e menu, nem em cancelar, desfazer, conflito, alergia e dado de saúde.
 */
import lago from './lago.avif';
import luz from './luz.avif';
import mar from './mar.avif';
import nuvem from './nuvem.avif';
import praia from './praia.avif';
import serra from './serra.avif';

export const FOTOS = { mar, lago, luz, praia, serra, nuvem } as const;
/** `cor` segura o lugar enquanto a foto chega. */
export const CORES: Record<keyof typeof FOTOS, string> = { mar: '#a9b3c9', lago: '#6f929c', luz: '#b9ccd6', praia: '#8f8c90', serra: '#ecc4bd', nuvem: '#b3a99f' };
export const CENAS = {
  agenda: 'mar',
  fecha: 'mar',
  // `ficha` e `gente` são sempre de pessoa: a equipe, o contato. `paciente` e `pacientes` viram animal na veterinária.
  ficha: 'lago',
  paciente: 'lago',
  empresa: 'lago',
  gente: 'lago',
  pacientes: 'lago',
  tutor: 'lago',
  fotos: 'lago',
  celular: 'lago',
  assina: 'luz',
  papel: 'luz',
  tarefa: 'luz',
  prato: 'luz',
  recebe: 'praia',
  soma: 'praia',
  preco: 'praia',
  sessoes: 'praia',
  regra: 'serra',
  grafico: 'serra',
  aparelho: 'nuvem',
  traz: 'nuvem',
  estoque: 'nuvem',
  aviso: 'nuvem',
} as const satisfies Record<string, keyof typeof FOTOS>;
export type Capa = keyof typeof CENAS;
