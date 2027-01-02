// @vitest-environment happy-dom
import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le } = vi.hoisted(() => ({ le: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le }));

import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Recibos from '../recibos/Recibos.svelte';
import Caixa from './Caixa.svelte';

/** Mais do que cabe em várias páginas pequenas: quantas idas ao servidor até a tela aparecer, e quantas linhas ela desenha. */
const MES = 520;
const caixa = (i: number): object => ({ id: `l${i}`, tipo: 'entrada', situacao: 'previsto', descricao: 'Consulta', categoria: 'atendimentos', valor: 20_000, taxa: 0, forma: null, vence_em: sessao.hoje, dia: sessao.hoje, atrasado: false, confirmado_em: null, paciente: { id: `p${i}`, nome: `Pessoa ${i}` }, convenio: null, orcamento_id: null, parcela: 1, parcelas: 1, cancelado_motivo: null, versao: 1 });
const recibo = (i: number): object => ({ id: `r${i}`, tipo: 'recibo', numero: `2026/${i}`, paciente_id: `p${i}`, paciente: `Pessoa ${i}`, pagador: `Pessoa ${i}`, valor: 20_000, pago_em: sessao.hoje, cancelado_em: null, refeito_por: null, lancamentos: [`l${i}`], versao: 1 });
let idas: string[];
let tela: Record<string, unknown> | undefined;

/** Como o servidor faz: sem `limite`, a página é pequena; com ele, vai até 3000. */
function servidor(caminho: string): object {
  const q = new URL(caminho, 'http://x').searchParams;
  const doCaixa = caminho.startsWith('/caixa?');
  // Os que saíram no nome de outro são outra pergunta, de qualquer mês.
  if ((!doCaixa && !caminho.startsWith('/recibos?')) || q.has('outro')) return { itens: [], cursor: null };
  idas.push(caminho);
  const cabem = Math.min(3_000, Number(q.get('limite') ?? (doCaixa ? 100 : 50)));
  const de = Number(q.get('cursor') ?? 0);
  const ate = Math.min(MES, de + cabem);
  return { itens: Array.from({ length: ate - de }, (_, i) => (doCaixa ? caixa : recibo)(de + i)), cursor: ate < MES ? String(ate) : null, somas: { entrou: 0, saiu: 0, a_entrar: MES * 20_000, a_sair: 0, taxas: 0 } };
}
async function abre(T: Component): Promise<string> {
  tela = mount(T, { target: document.body });
  flushSync();
  await vi.waitFor(() => {
    flushSync();
    expect(document.body.textContent).toContain('Pessoa 0');
  }, 5_000);
  return document.body.textContent.replace(/\s+/g, ' ');
}
beforeEach(() => {
  idas = [];
  le.mockReset().mockImplementation(async (c: string) => servidor(c));
  sessao.eu = { permissoes: ['VerFinanceiro', 'EditarFinanceiro'], modulos: [], areas: ['medica'], area: 'medica', clinica: { fuso: 'America/Sao_Paulo' }, usuario: { id: 'nico', profissional_id: null } } as unknown as Eu;
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
});

it('o caixa do mês vem numa ida só, com todas as linhas na conta e só cinquenta desenhadas', async () => {
  const texto = await abre(Caixa);
  expect(idas).toHaveLength(1);
  expect(texto).toMatch(/520 lançamentos/);
  expect(document.querySelectorAll('tbody tr')).toHaveLength(50);
});
it('os recibos do mês também', async () => {
  const texto = await abre(Recibos);
  expect(idas).toHaveLength(1);
  expect(texto).toMatch(/520 recibos valem/);
});
