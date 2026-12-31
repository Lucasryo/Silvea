// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';

const { le } = vi.hoisted(() => ({ le: vi.fn() }));
let deu: ((c: string) => void) | null = null;
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le, quandoFizer: (f: typeof deu) => void (deu = f) }));

import { SISTEMAS } from '../areas/sistemas';
import { passos } from '../desfazer/passos.svelte';
import * as regra from '../desfazer/regra';
import { sessao } from '../nucleo/sessao.svelte';
import type { Atendimento, Eu } from '../nucleo/tipos';
import Folha from './Folha.svelte';

const a = {
  id: 'a1', versao: 1, compromisso_id: null, situacao: 'aberto', paciente: { id: 'teresa', nome: 'Teresa Exemplo', nascimento: '1980-01-01' }, profissional: { id: 'marina', nome: 'Marina' },
  comecou_em: '2026-12-21T13:00:00Z', encerrou_em: null, evolucao: '', texto: '', queixa: '', exame: '', conduta: '', alergias: [], alergias_contadas: [], receitas: [], ajuda_ia: [], adendos: [], marcas: [],
} as unknown as Atendimento;
let tela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  sessao.eu = null;
  vi.restoreAllMocks();
});

it('Atender é um passo, e a folha que abre depois dele não lê a consulta de novo; o passo seguinte lê', async () => {
  vi.stubGlobal('scrollTo', () => {});
  le.mockImplementation(async (u: string) => (u === '/atendimentos/a1' ? a : { itens: [] }));
  sessao.sistemas = { SISTEMAS } as unknown as typeof sessao.sistemas;
  sessao.eu = { usuario: { id: 'u', nome: 'Marina', profissional_id: 'marina' }, clinica: { id: 'c', fuso: 'America/Sao_Paulo' }, modulos: [], permissoes: ['Prescrever', 'EditarProntuario', 'LerProntuario'] } as unknown as Eu;
  vi.spyOn(regra, 'leCabecalho').mockReturnValue({ id: 'p1', titulo: 'Atender', pode: false } as unknown as regra.PassoFeito);
  const larga = passos.liga();
  deu!('p1');
  const conta = (): string[] => le.mock.calls.map((c) => c[0] as string).filter((u) => u === '/atendimentos/a1' || u.startsWith('/documentos'));
  tela = mount(Folha, { target: document.body, props: { a, onoutra: async () => {} } });
  const assenta = async (): Promise<void> => { for (let i = 0; i < 10; i++) { flushSync(); await new Promise((r) => setTimeout(r, 5)); } };
  await assenta();
  // Só os papéis de hoje, uma vez.
  expect(conta()).toEqual([expect.stringMatching(/^\/documentos/)]);
  deu!('p1');
  await assenta();
  expect(conta()).toContain('/atendimentos/a1');
  larga();
});
