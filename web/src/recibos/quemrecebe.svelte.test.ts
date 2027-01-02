// @vitest-environment happy-dom
import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le, pede } = vi.hoisted(() => ({ le: vi.fn(), pede: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le, pede }));

import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import DoPagamento from './DoPagamento.svelte';
import PopAnual from './PopAnual.svelte';
import Recibos from './Recibos.svelte';
import type { PagoNoAno, Recebeu } from './tipos';

/** Quem recebeu se sabe antes do papel: sem isso o botão não existe, e a pessoa responde ali mesmo. */
const SEM: Recebeu = { cnpj: null, profissional_id: null, nome: null, falta_cpf: true };
const teo: Recebeu = { cnpj: null, profissional_id: 'teo', nome: 'Téo Prado', falta_cpf: false };
const iara: Recebeu = { cnpj: null, profissional_id: 'iara', nome: 'Iara Luz', falta_cpf: false };
const daClinica: Recebeu = { cnpj: '11222333000181', profissional_id: null, nome: null, falta_cpf: false };
const pago = (id: string, recebeu: Recebeu[]): PagoNoAno => ({ lancamento_id: id, dia: '2026-12-10', descricao: 'Consulta', profissional: null, recibo: null, valor: 20_002, pagador: 'Nair Coelho', cpf: '52998224725', recebeu });
let itens: PagoNoAno[];
let tela: Record<string, unknown> | undefined;
const nada = (): void => {};
const de = { x: 0, y: 0, w: 0, h: 0 };
const texto = (): string => document.body.textContent.replace(/[\s\u00a0]+/g, ' ');
const botao = (t: string): HTMLButtonElement | undefined => [...document.querySelectorAll('button')].find((x) => x.textContent.trim().startsWith(t));
const mostra = (t: string): Promise<void> => vi.waitFor(() => {
  flushSync();
  expect(texto()).toContain(t);
}, 3_000);
beforeEach(() => {
  sessao.eu = { permissoes: ['ReceberNoBalcao'], modulos: [], clinica: { fuso: 'America/Sao_Paulo' }, usuario: { id: 'u', profissional_id: null } } as unknown as Eu;
  le.mockImplementation(async (c: string) => {
    if (c.startsWith('/recibos?')) return { itens: [] };
    if (c.startsWith('/agenda?')) return { profissionais: [{ id: 'teo', nome: 'Téo Prado' }, { id: 'iara', nome: 'Iara Luz' }] };
    return { ano: Number(/ano=(\d+)/.exec(c)?.[1] ?? 2026), pagadores: [{ nome: 'Nair Coelho', cpf: '52998224725', total: 20_002 }], itens };
  });
  pede.mockImplementation(async () => {
    itens = itens.map((i) => ({ ...i, recebeu: [teo] }));
    return { recebeu: [teo] };
  });
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  sessao.eu = null;
  vi.clearAllMocks();
});
const abre = (c: unknown, props: Record<string, unknown>): void => void (tela = mount(c as Component<Record<string, unknown>>, { target: document.body, props }));

it('sem saber quem atendeu, pergunta antes de dar o recibo', async () => {
  itens = [pago('p1', [SEM])];
  abre(DoPagamento, { p: { id: 'p1', valor: 20_002, dia: '2026-12-10', paciente: { id: 'nair', nome: 'Nair Coelho' } } });
  await mostra('Quem atendeu?');
  await mostra('Téo Prado');
  expect(pede).not.toHaveBeenCalled();
  botao('Téo Prado')!.click();
  await mostra('Recebido por Téo Prado, no CPF');
  expect(pede.mock.calls[0]).toEqual(['PUT', '/pagamentos/p1/quem-atendeu', { profissional_id: 'teo' }]);
});
it('falta o CPF de quem atendeu: diz de quem, e nunca usa o de outro', async () => {
  itens = [pago('p1', [{ ...teo, falta_cpf: true }])];
  abre(DoPagamento, { p: { id: 'p1', valor: 20_002, dia: '2026-12-10', paciente: { id: 'nair', nome: 'Nair Coelho' } } });
  await mostra('Falta o CPF de Téo Prado');
  expect(texto()).not.toContain('Iara');
});
it('o recibo do ano mostra as partes, e não sai enquanto falta saber quem recebeu', async () => {
  itens = [pago('p1', [daClinica]), pago('p2', [iara]), pago('p3', [SEM])];
  abre(PopAnual, { paciente: 'nair', nome: 'Nair Coelho', de, onfecha: nada });
  await mostra('Quem atendeu?');
  const ver = (): HTMLButtonElement => botao('Ver a folha')!;
  expect(ver().disabled).toBe(true);
  pede.mockImplementation(async () => {
    itens = [itens[0]!, itens[1]!, pago('p3', [teo])];
    return { recebeu: [teo] };
  });
  await mostra('Téo Prado');
  botao('Téo Prado')!.click();
  await mostra('A folha sai em 3 partes');
  expect(texto()).toContain('Recebido no CNPJ 11.222.333/0001-81');
  expect(texto()).toContain('Recebido por Iara Luz, no CPF');
  expect(ver().disabled).toBe(false);
});
it('a mesma pessoa atendeu em vários: responde uma vez só, se quiser', async () => {
  itens = [pago('p1', [SEM]), pago('p2', [SEM]), pago('p3', [iara]), pago('p4', [SEM])];
  abre(PopAnual, { paciente: 'nair', nome: 'Nair Coelho', de, onfecha: nada });
  await mostra('Vale também para os outros 2 pagamentos');
  document.querySelector<HTMLInputElement>('input[type=checkbox]')!.click();
  await mostra('Téo Prado');
  botao('Téo Prado')!.click();
  await vi.waitFor(() => expect(pede).toHaveBeenCalledTimes(3));
  expect(pede.mock.calls.map((c) => c[1])).toEqual(['p2', 'p4', 'p1'].map((x) => `/pagamentos/${x}/quem-atendeu`));
});
it('a lista diz quantos recibos saíram no nome de quem não recebeu, de qualquer mês, e leva até eles', async () => {
  const errado = { id: 'r1', tipo: 'recibo', numero: '2026/00007', paciente_id: 'nair', paciente: 'Nair Coelho', pagador: 'Nair Coelho', pagador_cpf: null, valor: 20_002, pago_em: '2026-03-10', emitido_em: '2026-03-10T12:00:00Z', emitido_por: null, cancelado_em: null, cancelado_motivo: null, refaz: null, refeito_por: null, lancamentos: ['p1'], recebeu_outro: { diz: 'Iara Luz', foi: 'Téo Prado' }, versao: 1 };
  le.mockImplementation(async (c: string) => ({ itens: c.includes('outro=true') ? [errado] : [], cursor: null }));
  abre(Recibos, {});
  await mostra('1 recibo saiu no nome de quem não recebeu.');
  botao('Ver qual')!.click();
  await mostra('2026/00007');
  expect(texto()).toContain('No nome de outro');
});
