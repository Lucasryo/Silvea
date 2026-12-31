// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le } = vi.hoisted(() => ({ le: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le }));

import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Um from './Um.svelte';

/** O extrato de um convênio grande: quantas idas ao servidor até a tela aparecer, e quantas linhas ela desenha. */
let linhas: number, idas: string[], tela: Record<string, unknown> | undefined;
const linha = (i: number): object => ({ id: `l${i}`, dia: sessao.hoje, paciente: { id: `p${i % 900}`, nome: `Pessoa ${i}` }, servico: 'Consulta', profissional: 'Marina', valor: 20_000, recebido: 0, negado: 0, situacao: 'enviado', compromisso_id: `c${i}`, senha: null, enviada_em: null, protocolo: null, paga_ate: null, recebido_em: null });
/** Como o servidor faz: sem `limite`, cinquenta por página; com ele, até 3000. */
function servidor(caminho: string): object {
  const q = new URL(caminho, 'http://x').searchParams;
  if (caminho.includes('/numeros')) return { de: q.get('de'), ate: q.get('ate'), consultas: linhas, pacientes: 900, faltas: 0, atendimentos: linhas, faturado: linhas * 20_000, recebido: 0, em_aberto: linhas * 20_000, negado: 0, ticket_medio: 20_000, dias_ate_pagar: null, dias_do_atendimento: null, fichas: 900 };
  if (!caminho.includes('/extrato')) return { id: 'v1', nome: 'Convênio Exemplo', ativo: true, tambem: [], servicos: [], motivos: [], versao: 1 };
  idas.push(caminho);
  const de = Number(q.get('cursor') ?? 0), ate = Math.min(linhas, de + Math.min(3_000, Number(q.get('limite') ?? 50)));
  return { itens: Array.from({ length: ate - de }, (_, i) => linha(de + i)), cursor: ate < linhas ? String(ate) : null };
}
async function mostra(texto: string): Promise<void> {
  await vi.waitFor(() => {
    flushSync();
    expect(document.body.textContent.replace(/\s+/g, ' ')).toContain(texto);
  }, 5_000);
}
beforeEach(() => {
  idas = [];
  le.mockReset().mockImplementation(async (c: string) => servidor(c));
  sessao.eu = { permissoes: ['VerFinanceiro'], modulos: [], areas: ['medica'], area: 'medica', clinica: { fuso: 'America/Sao_Paulo' }, usuario: { id: 'nico', profissional_id: null } } as unknown as Eu;
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  rota.vai('/convenios/v1', true);
});

it.each([[1_297, 1], [3_889, 2], [15_564, 6]])('com %i linhas, o extrato vem em %i idas, inteiro, e desenha só quarenta', async (n, vezes) => {
  linhas = n;
  rota.vai('/convenios/v1', true);
  tela = mount(Um, { target: document.body, props: { id: 'v1' } });
  await mostra(`Linha por linha${n}`);
  expect(idas).toHaveLength(vezes);
  expect(document.querySelectorAll('tbody tr')).toHaveLength(40);
});
