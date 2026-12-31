// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

/** A resposta da primeira marcação se perde, a pessoa toca noutra hora, e o servidor devolve a primeira: vale o que ele guardou. */
const { pede, V } = vi.hoisted(() => {
  const vaga = (h: number): { profissional_id: string; sala_id: null; inicio: string; fim: string } => ({ profissional_id: 'marina', sala_id: null, inicio: `2027-01-20T${h}:00:00Z`, fim: `2027-01-20T${h}:30:00Z` });
  return { pede: vi.fn(), V: [vaga(13), vaga(17)] };
});
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), pede, le: async (u: string) => (u.startsWith('/agenda/vagas') ? { itens: V } : { itens: [], tipos: [], salas: [], equipamentos: [], proximos: [] }) }));

import { agenda } from '../agenda/estado.svelte';
import { SISTEMAS } from '../areas/sistemas';
import { ErroApi } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Atendimento, Eu, Profissional } from '../nucleo/tipos';
import PopRetorno from './PopRetorno.svelte';

const tipos = [{ id: 'retorno', nome: 'Retorno', duracao_min: 30 }];
const texto = (): string => document.body.textContent.replace(/\s+/g, ' ');
const toca = async (diz: string): Promise<void> => {
  const b = await vi.waitUntil(() => { flushSync(); return [...document.querySelectorAll('button')].find((x) => x.textContent.trim().startsWith(diz) && !x.disabled); }, { timeout: 10_000 });
  (b as HTMLButtonElement).click();
  flushSync();
};
let janela: Record<string, unknown> | undefined;
let escritos: string[];
let fechou: number;
vi.setConfig({ testTimeout: 30_000 });
beforeEach(() => {
  vi.stubGlobal('scrollTo', () => {});
  escritos = [];
  fechou = 0;
  pede.mockReset();
  agenda.comps.clear();
  sessao.sistemas = { SISTEMAS } as unknown as typeof sessao.sistemas;
  sessao.eu = { usuario: { id: 'u' }, clinica: { fuso: 'America/Sao_Paulo' }, modulos: [], permissoes: ['EditarAgenda'] } as unknown as Eu;
  agenda.profissionais = [{ id: 'marina', nome: 'Marina', curto: 'Marina', tipos }] as unknown as Profissional[];
  agenda.tipos = tipos as unknown as typeof agenda.tipos;
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

/** Marca às 10h, perde a resposta, e marca às 14h com o servidor devolvendo a das 10h. */
async function perdeEtroca(): Promise<void> {
  const a = { id: 'a1', compromisso_id: null, paciente: { id: 'teresa', nome: 'Teresa Prado' }, profissional: { id: 'marina' } } as unknown as Atendimento;
  let primeiro: Record<string, unknown> = {};
  pede.mockImplementationOnce(async (_m: string, _u: string, c: Record<string, unknown>) => {
    primeiro = { ...c, paciente: a.paciente, fim: V.find((v) => v.inicio === c.inicio)!.fim, situacao: 'marcado', versao: 1 };
    throw new ErroApi(0, 'interno', 'A resposta não chegou.');
  });
  pede.mockImplementationOnce(async () => primeiro);
  janela = mount(PopRetorno, { target: document.body, props: { a, dias: 30, de: undefined as never, onfecha: () => void fechou++, onescreve: (t: string) => void escritos.push(t) } });
  await toca('10:00');
  // Já vinha escolhida: o toque soltou, e outro escolhe de novo.
  if (!document.querySelector('[aria-checked="true"]')) await toca('10:00');
  await toca('Marcar 20/01 às 10:00');
  await vi.waitUntil(() => { flushSync(); return texto().includes('A resposta não chegou.'); });
  await toca('14:00');
  await toca('Marcar 20/01 às 14:00');
}

it('diz qual ficou, e escreve o horário que o servidor guardou', async () => {
  await perdeEtroca();
  await vi.waitUntil(() => { flushSync(); return texto().includes('Ficou marcado'); }, { timeout: 5000 });
  expect(texto()).toMatch(/Ficou marcado[^.]*10:00/);
  await toca('Ficar com');
  await vi.waitUntil(() => escritos.length && fechou);
  expect(escritos).toHaveLength(1);
  expect(escritos[0]).toContain('10:00');
});
it('mudar para a hora escolhida move o mesmo horário e escreve a nova', async () => {
  await perdeEtroca();
  pede.mockImplementationOnce(async (_m: string, _u: string, c: Record<string, unknown>) => ({ ...[...agenda.comps.values()][0], ...c, versao: 2 }));
  await toca('Mudar para');
  await vi.waitUntil(() => escritos.length && fechou);
  expect(pede.mock.calls[2]!.slice(0, 1)).toEqual(['PATCH']);
  expect(escritos).toHaveLength(1);
  expect(escritos[0]).toContain('14:00');
});
