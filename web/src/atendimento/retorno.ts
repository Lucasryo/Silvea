import { partes } from '../nucleo/tempo';
import type { Dia, Vaga } from '../nucleo/tipos';

/** Os prazos que mais se pede. O resto se ajusta no menos e no mais. */
export const PRAZOS: { d: number; t: string }[] = [
  { d: 7, t: '7 dias' },
  { d: 15, t: '15 dias' },
  { d: 30, t: '1 mês' },
  { d: 60, t: '2 meses' },
  { d: 90, t: '3 meses' },
  { d: 180, t: '6 meses' },
];

/** Nestas profissões a pessoa volta toda semana, no mesmo dia e na mesma hora. */
const TODA_SEMANA = new Set(['psicologia', 'fisioterapia', 'fono', 'terapia_ocupacional']);
export const todaSemana = (sistema: string | undefined): boolean => Boolean(sistema && TODA_SEMANA.has(sistema));

/** Como a profissão chama a volta: no botão, na janela e no texto. */
export const daVolta = (sistema: string | undefined): { nome: string; marcado: string; pedido: string; perto: string } =>
  todaSemana(sistema) ? { nome: 'Próxima sessão', marcado: 'Próxima sessão marcada', pedido: 'Próxima sessão sugerida', perto: 'Próxima sessão por volta de' } : { nome: 'Retorno', marcado: 'Retorno marcado', pedido: 'Retorno sugerido', perto: 'Retorno por volta de' };

/** O prazo que já vem escolhido: o que está no texto, o que a clínica disse no serviço, e por fim o costume da profissão. */
export const prazoProvavel = (doTexto: number | null | undefined, doServico: number | null | undefined, sistema: string | undefined): number => doTexto || doServico || (todaSemana(sistema) ? 7 : 30);

/** O serviço da volta: o de retorno, se quem atende faz um. Sem ele, o mesmo de hoje, e por último o primeiro dele. */
export function servicoDaVolta<T extends { id: string; nome: string }>(faz: T[], deHoje: string | undefined): T | undefined {
  return faz.find((t) => /retorno/i.test(t.nome)) ?? faz.find((t) => t.id === deHoje) ?? faz[0];
}

/**
 * Até seis horários em volta do dia pedido, em ordem de data. A mesma hora de hoje vem primeiro na escolha: quem veio às
 * dez volta às dez. Depois, um por meio período, para não virar uma lista de cinquenta.
 */
export function escolheVagas(mesmaHora: Vaga[], soltas: Vaga[], alvo: Dia, fuso: string): { vagas: Vaga[]; melhor: Vaga | null } {
  const longe = (v: Vaga): number => Math.abs(Date.parse(v.inicio) - Date.parse(`${alvo}T15:00:00Z`));
  const chave = (v: Vaga): string => { const p = partes(v.inicio, fuso); return `${p.dia}${p.min < 720}`; };
  const perto = (v: Vaga[]): Vaga[] => [...v].sort((a, b) => longe(a) - longe(b));
  const visto = new Set<string>(), v: Vaga[] = [];
  const poe = (x: Vaga): void => {
    if (v.length >= 6 || visto.has(chave(x))) return;
    visto.add(chave(x));
    v.push(x);
  };
  const iguais = perto(mesmaHora);
  iguais.slice(0, 3).forEach(poe);
  perto(soltas).forEach(poe);
  const melhor = iguais[0] ?? v[0] ?? null;
  return { vagas: v.sort((a, b) => (a.inicio < b.inicio ? -1 : 1)), melhor };
}
