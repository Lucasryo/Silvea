import type { AreaId } from '../areas/tipos';
import { semAcento } from '../nucleo/texto';

/**
 * "Com o cardiologista" acha quem atende pela especialidade da ficha. A palavra de quem fala e a do cadastro quase
 * nunca são iguais: "ortopedista" é "Ortopedia e traumatologia". Vale o começo em comum, se ele for comprido.
 */
const VAGAS = new Set(['clinica', 'clinico', 'medica', 'medico', 'geral', 'saude', 'terapia', 'cirurgia', 'cirurgiao', 'esportiva', 'infantil', 'adulto', 'animais', 'animal']);
const palavras = (t: string): string[] => semAcento(t).split(/[^a-z]+/).filter((w) => w.length > 3);
function parecem(a: string, b: string): boolean {
  let i = 0;
  while (i < a.length && a[i] === b[i]) i++;
  // "Fono" é o começo inteiro de "fonoaudiologia", mesmo sendo curto.
  if (i === a.length && i >= 4) return true;
  return i >= 5 && i >= Math.min(a.length, b.length) * 0.6;
}
export function faz(dito: string, especialidades: string[]): string | null {
  const w = palavras(dito);
  const geral = /\bclinic[oa] (?:medica|geral)\b|\bclinico\b/.test(semAcento(dito));
  return especialidades.find((e) => {
    const s = palavras(e);
    if (geral) return /clinica (?:medica|geral)/.test(semAcento(e));
    const fortes = w.filter((x) => !VAGAS.has(x));
    // "Cirurgião vascular": o que distingue é a segunda palavra.
    return fortes.length > 0 && fortes.every((x) => s.some((y) => !VAGAS.has(y) && parecem(x, y)));
  }) ?? null;
}
const DA_AREA: Partial<Record<AreaId, RegExp>> = {
  medica: /^clinic/, odonto: /dentista|odonto|ortodont/, nutricao: /^nutri/, psicologia: /^psico/, veterinaria: /^veterin/, estetica: /^(?:dermato|estetic)/,
  fisioterapia: /^fisio/, fono: /^fono/, terapia_ocupacional: /^terap/,
  podologia: /^podolog/,
};
/** "Com a nutricionista", na clínica de nutrição: é qualquer pessoa que atende ali. */
export const daCasa = (dito: string, areas: AreaId[]): boolean => areas.some((a) => DA_AREA[a]?.test(semAcento(dito)));
