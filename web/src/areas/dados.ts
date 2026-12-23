import type { AreaId, Especie } from './tipos';

/** Um paciente inventado de cada área, para a miniatura que o painel da Silvea mostra na venda. */
export const VE: Record<AreaId, { nome: string; sub: string }> = {
  medica: { nome: 'Rosa Amaral', sub: '52 anos' },
  odonto: { nome: 'Raul Pimenta', sub: '41 anos' },
  nutricao: { nome: 'Beatriz Fontes', sub: '35 anos' },
  veterinaria: { nome: 'Mingau', sub: 'Gato, 7 anos, de Helena Tavares' },
  psicologia: { nome: 'Cecília Porto', sub: '31 anos' },
  fisioterapia: { nome: 'Vera Lúcio', sub: '56 anos' },
  fono: { nome: 'Ivo Santana', sub: '68 anos' },
  terapia_ocupacional: { nome: 'Danilo Reis', sub: '38 anos' },
  estetica: { nome: 'Marta Viana', sub: '46 anos' },
  podologia: { nome: 'Otávio Senna', sub: '63 anos' },
};
export const ESPECIES: { v: Especie; t: string; femea?: string }[] = [
  { v: 'cao', t: 'Cão', femea: 'Cadela' }, { v: 'gato', t: 'Gato', femea: 'Gata' }, { v: 'ave', t: 'Ave' }, { v: 'coelho', t: 'Coelho', femea: 'Coelha' },
  { v: 'roedor', t: 'Roedor' }, { v: 'reptil', t: 'Réptil' }, { v: 'cavalo', t: 'Cavalo', femea: 'Égua' }, { v: 'bovino', t: 'Bovino', femea: 'Vaca' }, { v: 'outro', t: 'Outro' },
];
export const especie = (v: Especie, sexo?: string | null): string => {
  const e = ESPECIES.find((x) => x.v === v) ?? ESPECIES.at(-1)!;
  return (sexo === 'femea' && e.femea) || e.t;
};
