import { mesDe, nomeMes, primeiroDia, somaMes, ultimoDia } from '../dinheiro/mes';
import type { Repasses } from '../dinheiro/tipos';
import { naFala } from '../areas/palavras.svelte';
import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Dia, Lista } from '../nucleo/tipos';
import { semRepasse } from '../repasses/sozinho';
import { SEM_DADO } from './leitura';
import { semRepasse as comSobra } from './margem';
import type { Modelo, Periodo, Rdo, Relatorio } from './tipos';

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
  const veio = await le<Relatorio>(caminho, { sinal });
  const r: Relatorio = { ...veio, nome: naFala(veio.nome), definicoes: veio.definicoes.map((x) => naFala(x)), colunas: veio.colunas.map((c) => ({ ...c, nome: naFala(c.nome) })) };
  return id === 'margem' && r.linhas.some((l) => l[5] === SEM_DADO) && (await semRepasse()) ? comSobra(r) : r;
}

/** Os relatórios que a pessoa pode tirar, com as palavras da profissão. */
export const modelos = (): Promise<Lista<Modelo>> =>
  le<Lista<Modelo>>('/relatorios').then((l) => ({ ...l, itens: l.itens.map((m) => ({ ...m, grupo: naFala(m.grupo), nome: naFala(m.nome), diz: naFala(m.diz) })) }));
export const diaNaFala = (r: Rdo): Rdo => ({
  ...r,
  numeros: r.numeros.map((x) => ({ ...x, grupo: naFala(x.grupo), nome: naFala(x.nome), diz: naFala(x.diz) })),
  mudou: r.mudou.map((x) => ({ ...x, nome: naFala(x.nome) })),
  tabelas: Object.fromEntries(Object.entries(r.tabelas).map(([k, t]) => [k, { ...t, colunas: t.colunas.map((c) => ({ ...c, nome: naFala(c.nome) })) }])),
});
