import { mesDe, nomeMes, primeiroDia, somaMes, ultimoDia } from '../dinheiro/mes';
import type { Repasses } from '../dinheiro/tipos';
import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Dia } from '../nucleo/tipos';
import { semRepasse } from '../repasses/sozinho';
import { SEM_DADO } from './leitura';
import { semRepasse as comSobra } from './margem';
import type { Periodo, Relatorio } from './tipos';

/** O mês em que a margem abre sozinha: `certo` diz se o repasse dele está mesmo fechado. */
export interface MesDaMargem extends Periodo { certo: boolean; corre?: boolean }
const PROCURA = 3;
/** Sem o repasse fechado não há sobra. Procura para trás o último mês fechado e, se não achar, fica no mês passado. */
export async function mesDaMargem(hoje: Dia): Promise<MesDaMargem> {
  const atual = mesDe(hoje);
  const mes = (n: number, certo: boolean): MesDaMargem => ({ de: primeiroDia(somaMes(atual, -n)), ate: ultimoDia(somaMes(atual, -n)), certo });
  // Sem repasse na clínica não há o que esperar fechar.
  if (await semRepasse()) return { de: primeiroDia(atual), ate: hoje, certo: false, corre: true };
  if (sessao.tem('repasses'))
    for (let n = 1; n <= PROCURA; n++) {
      const r = await le<Repasses>(`/repasses?mes=${somaMes(atual, -n)}`).catch(() => null);
      if (r?.fechado) return mes(n, true);
    }
  return mes(1, false);
}
export const dizMesDaMargem = (m: MesDaMargem, curto = false): string => `De ${nomeMes(mesDe(m.de))}, ${m.certo ? curto ? 'com repasse fechado' : 'o último mês com o repasse fechado' : m.corre ? 'até hoje' : 'o mês passado'}.`;

/** O relatório como ele deve ser lido. Na margem de quem atende sozinho, a sobra não espera um repasse que não existe. */
export async function pegaRelatorio(id: string, caminho: string, sinal?: AbortSignal): Promise<Relatorio> {
  const r = await le<Relatorio>(caminho, { sinal });
  return id === 'margem' && r.linhas.some((l) => l[5] === SEM_DADO) && (await semRepasse()) ? comSobra(r) : r;
}
