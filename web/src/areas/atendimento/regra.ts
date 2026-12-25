import type { PlanoCurto } from '../nutricao/tipos';
import { escreve } from '../numero';
import type { Avaliacao, Ficha, Tratamento } from '../tipos';

/** O plano que a consulta abre: o rascunho que está na mão, senão o que vale, senão o último. */
export const doPlano = (l: PlanoCurto[]): PlanoCurto | undefined => l.find((p) => p.situacao === 'rascunho') ?? l.find((p) => p.situacao === 'valendo') ?? l[0];

/** Em qual sessão a pessoa está: a de hoje, se já foi marcada, ou a próxima. */
export function naVez(t: Tratamento, atendimento: string): number {
  const ja = t.sessoes.some((s) => s.atendimento_id === atendimento && s.como === 'feita');
  return Math.min(t.total, t.feitas + (ja ? 0 : 1));
}

/** A medida que a ficha acompanha, com o quanto mudou desde a vez anterior: "62,4 kg, menos 1,2". */
export function resumoDaFicha(f: Ficha, a: Avaliacao, antes?: Avaliacao): string {
  const campos = f.partes.flatMap((p) => p.campos);
  for (const id of f.linhas) {
    const c = campos.find((x) => x.id === id) ?? f.contas.find((x) => x.id === id);
    const v = a.valores[id] ?? a.contas[id];
    if (!c || typeof v !== 'number') continue;
    // Sem unidade, o número sozinho não diz de que é: leva o nome junto.
    const nome = c.unidade ? '' : `${('curto' in c && c.curto) || c.nome} `;
    const casas = c.casas ?? 1, w = antes && (antes.valores[id] ?? antes.contas[id]);
    const d = typeof w === 'number' ? Number((v - w).toFixed(casas)) : 0;
    return `${nome}${escreve(v, casas)}${c.unidade ? (c.unidade === '°' ? '°' : ` ${c.unidade}`) : ''}${d ? `, ${d > 0 ? 'mais' : 'menos'} ${escreve(Math.abs(d), casas)}` : ''}`;
  }
  return f.nome;
}
/** Ao lado do texto só vai a ficha da profissão de quem atende: a casa com fisio e fono tem as duas, e uma não vê a da outra. */
export const fichasDela = <T extends { id: string }>(partes: { fichas?: string[] }[], daCasa: T[]): T[] => daCasa.filter((f) => partes.some((p) => p.fichas?.includes(f.id)));
