import type { AreaId, Areas } from './tipos';

export const ordemDe = (a: Areas): AreaId[] => a.ordem ?? a.itens.filter((x) => x.escolhida).map((x) => x.id);

/** Numa casa de várias áreas, a ferramenta é de quem trabalha com ela. Módulo que nenhuma área da casa pede foi ligado à mão, e vale para todos. */
export function ehDaMinha(a: Areas | null, modulo: string): boolean {
  if (!a?.minha) return true;
  const donas = a.itens.filter((x) => x.escolhida && x.modulos.includes(modulo));
  return !donas.length || donas.some((x) => x.id === a.minha);
}
