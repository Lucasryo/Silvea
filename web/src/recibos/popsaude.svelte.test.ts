// @vitest-environment happy-dom
import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';

const { le, pede } = vi.hoisted(() => ({ le: vi.fn(), pede: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le, pede }));
vi.mock('../nucleo/envio', async (o) => ({ ...(await o<object>()), guardaNoAparelho: vi.fn() }));

import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import PopSaude from './PopSaude.svelte';
import type { Lancar } from './saude';

let tela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  sessao.eu = null;
});
const um = (n: number, x: Partial<Lancar> = {}): Lancar => ({ lancamento_id: `l${n}`, profissional_id: 'm', profissional: 'Dra. Marina', dia: '2026-12-10', paciente_id: 'p', paciente: `Pessoa ${n}`, paciente_cpf: '11144477735', pagador: `Pessoa ${n}`, pagador_cpf: '11144477735', outro_paga: false, o_que: 'Consulta', valor: 10_000, marca_id: null, lancado: null, lancado_em: null, situacao: 'falta', falta: [], ate: '2027-02-28', ...x });
const texto = (): string => document.body.textContent.replace(/[\s\u00a0]+/g, ' ');
const mostra = (t: string): Promise<void> => vi.waitFor(() => {
  flushSync();
  expect(texto()).toContain(t);
}, 3_000);
const botao = (t: string): HTMLButtonElement => {
  const b = [...document.querySelectorAll('button')].filter((x) => x.textContent.trim().startsWith(t));
  if (b.length !== 1) throw new Error(`"${t}": ${[...document.querySelectorAll('button')].map((x) => x.textContent.trim()).join(' | ')}`);
  return b[0]!;
};

it('a lista desce em páginas, a conta vem do servidor, e o arquivo marca o que ainda não desceu', async () => {
  sessao.eu = { permissoes: ['VerFinanceiro', 'EditarFinanceiro'], modulos: [], areas: ['medica'], area: 'medica', clinica: { fuso: 'America/Sao_Paulo' }, usuario: { id: 'nico', profissional_id: null } } as unknown as Eu;
  const pagina = { usa: true, de: '2026-01-01', ate: '2026-12-21', arquivos: [{ ano: '2026', profissional_id: 'm', profissional: 'Dra. Marina', quantos: 130 }] };
  le.mockImplementation(async (c: string) => {
    if (c.startsWith('/receita-saude/arquivo')) return { nome: 'a.csv', texto: 'x', quantos: 2, soma: 20_000, restam: 0, fora: [], itens: [1, 130].map((n) => ({ lancamento_id: `l${n}`, profissional_id: 'm', valor: 10_000, dia: '2026-12-10' })) };
    if (c.includes('depois=')) return { ...pagina, itens: [um(3)], proximo: null };
    if (c.includes('ver=lancado')) return { ...pagina, itens: [um(9, { situacao: 'lancado', lancado: 10_000, marca_id: 'k', lancado_em: '2026-12-11' })], proximo: null, falta: 130, lancados: 7 };
    return { ...pagina, itens: [um(1), um(2)], proximo: '2026-12-10_l2_m', falta: 130, lancados: 7 };
  });
  tela = mount(PopSaude as unknown as Component<Record<string, unknown>>, { target: document.body, props: { de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {}, onmudou: () => {} } });
  await mostra('Pessoa 2');
  expect(texto()).toContain('Falta lançar 130');
  expect(texto()).toContain('Lançados 7');
  botao('Mostrar mais').click();
  await mostra('Pessoa 3');
  expect(le.mock.calls.at(-1)![0]).toBe('/receita-saude?ver=falta&depois=2026-12-10_l2_m');
  expect(texto()).not.toContain('Mostrar mais');
  botao('Baixar').click();
  await mostra('Marcar 2, R$ 200');
  botao('Marcar 2').click();
  await vi.waitFor(() => expect(pede).toHaveBeenCalled());
  expect((pede.mock.calls[0]![2] as { itens: { lancamento_id: string }[] }).itens.map((i) => i.lancamento_id)).toEqual(['l1', 'l130']);
  [...document.querySelectorAll<HTMLElement>('[role=radio]')].find((x) => x.textContent.includes('Lançados'))!.click();
  await mostra('Pessoa 9');
  expect(texto()).not.toContain('Pessoa 2');
});
it('sem quem atendeu, a lista pergunta uma linha por vez, e a equipe se busca uma vez só', async () => {
  sessao.eu = { permissoes: ['VerFinanceiro', 'EditarFinanceiro'], modulos: [], areas: ['medica'], area: 'medica', clinica: { fuso: 'America/Sao_Paulo' }, usuario: { id: 'nico', profissional_id: null } } as unknown as Eu;
  le.mockReset().mockImplementation(async (c: string) => c.startsWith('/agenda?') ? { profissionais: [{ id: 'teo', nome: 'Téo Prado' }] } : { usa: true, de: '2026-01-01', ate: '2026-12-21', arquivos: [], itens: [1, 2, 3].map((n) => um(n, { profissional_id: null, profissional: null, falta: ['quem_atendeu'] })), proximo: null, falta: 3, lancados: 0, vieram_pagos: { quantos: 1, valor: 50_000 } });
  pede.mockReset().mockResolvedValue({ recebeu: [] });
  tela = mount(PopSaude as unknown as Component<Record<string, unknown>>, { target: document.body, props: { de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {}, onmudou: () => {} } });
  await mostra('Pessoa 3');
  expect(texto()).toContain('1 pagamento veio de outro sistema já pago');
  expect(texto()).not.toContain('Quem atendeu?');
  document.querySelector<HTMLButtonElement>('button[aria-label="Dizer quem atendeu Pessoa 2"]')!.click();
  await mostra('Téo Prado');
  expect(le.mock.calls.filter((c) => String(c[0]).startsWith('/agenda?'))).toHaveLength(1);
  botao('Téo Prado').click();
  await vi.waitFor(() => expect(pede).toHaveBeenCalledWith('PUT', '/pagamentos/l2/quem-atendeu', { profissional_id: 'teo' }));
});

