import { sessao } from '../nucleo/sessao.svelte';

export type Parte = 'dia' | 'lista' | 'opiniao';
/** Três jeitos de olhar os números: o dia fechado, a pergunta de cada um e o que o paciente achou. */
export const PARTES = (): { v: Parte; t: string }[] => [
  ...(sessao.pode('VerIndicadores') || sessao.pode('VerFinanceiro') ? [{ v: 'dia' as const, t: 'O dia' }] : []),
  ...((['VerIndicadores', 'VerFinanceiro', 'VerFichaPaciente', 'VerAuditoria'] as const).some((p) => sessao.pode(p)) ? [{ v: 'lista' as const, t: 'Relatórios' }] : []),
  ...(sessao.pode('VerIndicadores') || sessao.eu?.usuario.profissional_id ? [{ v: 'opiniao' as const, t: 'Opinião' }] : []),
];
/** `opiniao` é uma parte e também um relatório: com período no endereço, é o relatório. */
export function parteDe(pedaco: string | undefined, temPeriodo: boolean): Parte {
  const p = pedaco === 'dia' ? 'dia' : pedaco === 'opiniao' && !temPeriodo ? 'opiniao' : pedaco ? 'lista' : undefined;
  const v = PARTES();
  return v.find((x) => x.v === p)?.v ?? v[0]?.v ?? 'lista';
}
