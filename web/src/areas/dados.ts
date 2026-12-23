import type { AreaId, Especie } from './tipos';

/** O que a clínica passa a ver com cada área: um nome de exemplo e o que entra na tela. */
export const VE: Record<AreaId, { nome: string; sub: string; ficha: string }> = {
  medica: { nome: 'Rosa Amaral', sub: '52 anos', ficha: 'Medidas do corpo e escalas' },
  odonto: { nome: 'Raul Pimenta', sub: '41 anos', ficha: '' },
  nutricao: { nome: 'Beatriz Fontes', sub: '35 anos', ficha: 'Peso, circunferências e dobras' },
  veterinaria: { nome: 'Mingau', sub: 'Gato, 7 anos, de Helena Tavares', ficha: 'Peso, temperatura e escore corporal' },
  psicologia: { nome: 'Cecília Porto', sub: '31 anos', ficha: 'Escalas com a soma pronta' },
  fisioterapia: { nome: 'Vera Lúcio', sub: '56 anos', ficha: 'Dor, amplitude e força' },
  fono: { nome: 'Ivo Santana', sub: '68 anos', ficha: 'Fala e deglutição' },
  terapia_ocupacional: { nome: 'Danilo Reis', sub: '38 anos', ficha: 'Atividades do dia' },
  estetica: { nome: 'Marta Viana', sub: '46 anos', ficha: 'Pele no tempo' },
  podologia: { nome: 'Otávio Senna', sub: '63 anos', ficha: 'Ficha do pé' },
};
export const FAZ: Record<string, string> = {
  arcada_3d: 'A boca em 3D, com o plano por visita',
  vacinas: 'Carteira de vacinas e quem está para tomar',
  nutricao: 'Plano alimentar, trocas e lista de compras',
  veterinaria: 'Animais e tutores, e a dose pelo peso',
  internacao: 'Internação, com o próximo cuidado de cada box',
  sessoes_fisio: 'Sessões contadas: a de hoje e quantas faltam',
  nota_sigilosa: 'Anotação que só quem escreveu abre',
  mapa_aplicacao: 'Mapa de aplicação, com produto e lote',
};

export const ESPECIES: { v: Especie; t: string; femea?: string }[] = [
  { v: 'cao', t: 'Cão', femea: 'Cadela' }, { v: 'gato', t: 'Gato', femea: 'Gata' }, { v: 'ave', t: 'Ave' }, { v: 'coelho', t: 'Coelho', femea: 'Coelha' },
  { v: 'roedor', t: 'Roedor' }, { v: 'reptil', t: 'Réptil' }, { v: 'cavalo', t: 'Cavalo', femea: 'Égua' }, { v: 'bovino', t: 'Bovino', femea: 'Vaca' }, { v: 'outro', t: 'Outro' },
];
export const especie = (v: Especie, sexo?: string | null): string => {
  const e = ESPECIES.find((x) => x.v === v) ?? ESPECIES.at(-1)!;
  return (sexo === 'femea' && e.femea) || e.t;
};
