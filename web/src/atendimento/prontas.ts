import type { AreaId } from '../areas/tipos';

/** As frases que a barra abre. Ficam longe dos modelos, que só carregam com a janela deles. */
type Pronta = { atalho: string; texto: string };
const VOLTAR: Pronta[] = [
  { atalho: 'retorno', texto: 'Retorno em ___ dias.' },
  { atalho: 'alerta', texto: 'Voltar antes se ___.' },
];
const DOR: Pronta = { atalho: 'dor', texto: 'Dor em ___, há ___, força ___ de 10.' };
const PRESSAO: Pronta = { atalho: 'pressao', texto: 'Pressão ___ por ___, frequência ___.' };
const PROXIMA: Pronta = { atalho: 'proxima', texto: 'Para a próxima: ___.' };
const PRONTAS: Record<AreaId, Pronta[]> = {
  medica: [{ atalho: 'normal', texto: 'Bom estado geral, corado, hidratado, sem febre.' }, PRESSAO, ...VOLTAR, DOR],
  odonto: [PRESSAO, ...VOLTAR, DOR],
  nutricao: [{ atalho: 'combinado', texto: 'Combinado: ___, ___ vezes por semana.' }, ...VOLTAR],
  veterinaria: [{ atalho: 'normal', texto: 'Ativo, hidratado, mucosas rosadas, sem febre.' }, ...VOLTAR],
  psicologia: [PROXIMA, { atalho: 'combinado', texto: 'Combinado: ___.' }],
  fisioterapia: [DOR, PRESSAO, PROXIMA, ...VOLTAR],
  fono: [PROXIMA, ...VOLTAR],
  terapia_ocupacional: [PROXIMA, ...VOLTAR],
  estetica: [{ atalho: 'cuidados', texto: 'Cuidados em casa: ___.' }, PROXIMA, ...VOLTAR],
  podologia: [{ atalho: 'cuidados', texto: 'Cuidados em casa: ___.' }, DOR, PROXIMA, ...VOLTAR],
};
/** Frases que já vêm prontas em cada profissão. As da pessoa e da clínica aparecem antes. */
export const frasesDe = (area: AreaId): Pronta[] => PRONTAS[area];
