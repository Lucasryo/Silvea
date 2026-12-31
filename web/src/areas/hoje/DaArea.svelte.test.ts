// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

/** As vacinas do Hoje, com uma clínica de mentira que responde como o servidor: do dia mais antigo ao mais novo, 30 por página. */
const { le } = vi.hoisted(() => ({ le: vi.fn<(caminho: string) => Promise<unknown>>() }));
vi.mock('../../nucleo/api', async (o) => ({ ...(await o<object>()), le }));

import { sessao } from '../../nucleo/sessao.svelte';
import { somaDias } from '../../nucleo/tempo';
import type { Eu } from '../../nucleo/tipos';
import DaArea from './DaArea.svelte';

let janela: Record<string, unknown> | undefined;
let doses: { id: string; proxima_em: string; vacina: string; paciente: { id: string; nome: string } }[];
/** Os pedidos feitos, na ordem. */
let pedidos: string[];
/** O que segura a resposta das atrasadas, para ver a tela antes dela. */
let segura: Promise<void> | undefined;

const dose = (nome: string, dias: number): (typeof doses)[number] => ({ id: nome, proxima_em: somaDias(sessao.hoje, dias), vacina: 'V10', paciente: { id: nome, nome } });
const varias = (quantas: number, dias: number, nome: string): typeof doses => Array.from({ length: quantas }, (_, i) => dose(`${nome} ${i}`, dias));
const texto = (): string => {
  flushSync();
  return document.body.textContent.replace(/\s+/g, ' ');
};
const abre = (): void => void (janela = mount(DaArea, { target: document.body, props: { area: 'veterinaria' } }));

beforeEach(() => {
  pedidos = [];
  segura = undefined;
  sessao.eu = { usuario: { id: 'u' }, modulos: ['vacinas'], permissoes: ['VerFichaPaciente'], areas: ['veterinaria'], area: 'veterinaria' } as unknown as Eu;
  le.mockImplementation(async (caminho) => {
    pedidos.push(caminho);
    const q = new URL(caminho, 'http://x').searchParams, de = q.get('de') ?? '', ate = q.get('ate')!, depois = Number(q.get('cursor') ?? 0);
    if (ate < sessao.hoje) await segura;
    const l = doses.filter((d) => d.proxima_em >= de && d.proxima_em <= ate).sort((a, b) => a.proxima_em.localeCompare(b.proxima_em));
    return { itens: l.slice(depois, depois + 30), cursor: l.length > depois + 30 ? String(depois + 30) : null };
  });
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
});

it('com mais de 120 doses atrasadas, as dos próximos dias continuam no cartão', async () => {
  doses = [...varias(150, -20, 'Atrasado'), dose('Farofa', 0), dose('Pipoca', 1)];
  abre();
  await vi.waitFor(() => expect(texto()).toContain('Vacinas em 7 dias'));
  expect(texto()).toContain('Farofa');
  expect(texto()).toContain('Pipoca');
  expect(texto()).not.toContain('Atrasado');
  await vi.waitFor(() => expect(texto()).toContain('30 ou mais atrasadas'));
});

it('o cartão aparece no primeiro pedido, sem esperar a conta das atrasadas', async () => {
  let solta = (): void => {};
  segura = new Promise((r) => (solta = r));
  doses = [...varias(3, -400, 'Atrasado'), dose('Farofa', 2)];
  abre();
  await vi.waitFor(() => expect(texto()).toContain('Farofa'));
  expect(pedidos[0]).toContain(`de=${sessao.hoje}`);
  expect(texto()).not.toContain('atrasada');
  solta();
  await vi.waitFor(() => expect(texto()).toContain('3 atrasadas'));
  expect(texto()).not.toContain('ou mais');
  expect(pedidos).toHaveLength(2);
});

it('clínica grande conta as atrasadas pelos últimos meses, e só vai ao começo quando eles não enchem a página', async () => {
  const semana = varias(40, 3, 'Semana');
  doses = [...varias(31, -10, 'Atrasado'), ...semana];
  abre();
  await vi.waitFor(() => expect(texto()).toContain('30 ou mais atrasadas'));
  expect(pedidos).toHaveLength(2);
  expect(pedidos[1]).toContain('de=');
  await unmount(janela!);

  pedidos = [];
  doses = [...varias(2, -500, 'Antigo'), dose('Atrasado', -10), ...semana];
  abre();
  await vi.waitFor(() => expect(texto()).toContain('3 atrasadas'));
  expect(pedidos).toHaveLength(3);
  expect(pedidos[2]).not.toContain('de=');
});

it('sem dose para os próximos dias, não há cartão nem conta', async () => {
  doses = varias(5, -10, 'Atrasado');
  abre();
  await vi.waitFor(() => expect(pedidos).toHaveLength(1));
  await new Promise((r) => setTimeout(r));
  expect(texto().trim()).toBe('');
  expect(pedidos).toHaveLength(1);
});
