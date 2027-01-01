// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';

const { le, pede } = vi.hoisted(() => ({ le: vi.fn(), pede: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le, pede }));

import { passos } from '../desfazer/passos.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Recebido from './Recebido.svelte';

let tela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  sessao.eu = null;
  passos.aberto = null;
});
const texto = (): string => document.body.textContent.replace(/[\s\u00a0]+/g, ' ');
const mostra = (sim: string, nao: string): Promise<void> => vi.waitFor(() => {
  flushSync();
  expect(texto()).toContain(sim);
  expect(texto()).not.toContain(nao);
}, 3_000);

it('recebimento desfeito deixa de dizer que entrou, e não oferece recibo', async () => {
  sessao.eu = { permissoes: ['ReceberNoBalcao', 'EditarAgenda'], modulos: [], areas: ['medica'], area: 'medica', clinica: { fuso: 'America/Sao_Paulo' }, usuario: { id: 'bia', profissional_id: null } } as unknown as Eu;
  let entrou = true;
  le.mockImplementation(async (c: string) => {
    if (c === '/caixa/l1/caiu') return { valor: 50_000, entrou, falta: null, credito: 0, saldo: 0 };
    if (c.startsWith('/passos/')) return { versao: '1', titulo: 'Pagamento recebido', quem: null, quando: '', peso: 'leve', pode: true, por_que_nao: null, no_lugar: null, volta: [], fica: [], junto: [], pede: { motivo: false, pin: false } };
    return c.startsWith('/recibos') ? { itens: [] } : { itens: [], pagadores: [] };
  });
  pede.mockImplementation(async (_: string, c: string) => void (entrou = c.endsWith('/refazer')));
  tela = mount(Recebido, { target: document.body, props: { p: { id: 'l1', valor: 50_000, dia: '2026-12-21', paciente: { id: 'p1', nome: 'Nair Coelho' } }, diz: 'Nair Coelho', fecha: () => {} } });
  await mostra('Dar recibo', 'desfeito');
  expect(texto()).toContain('R$ 500 recebidos');
  await passos.volta('passo1');
  await mostra('Recebimento desfeito', 'Dar recibo');
  expect(texto()).not.toContain('recebidos');
  expect(texto()).not.toContain('Marcar a próxima vez');
  // Refazer traz o dinheiro de volta, e o recibo com ele.
  await passos.volta('passo1', true);
  await mostra('Dar recibo', 'desfeito');
});
