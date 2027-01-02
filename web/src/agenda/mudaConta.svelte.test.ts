// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

/** Trocar depois de atendido: a tela diz o que muda antes, pergunta da guia entregue e só então grava. */
const { le, pede } = vi.hoisted(() => ({ le: vi.fn(), pede: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le, pede }));
vi.mock('./quanto.svelte', () => ({ quanto: { busca: () => {}, de: () => null } }));

import { ErroApi } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Compromisso, Eu, Profissional } from '../nucleo/tipos';
import Ajusta from './Ajusta.svelte';
import { agenda } from './estado.svelte';
import { perguntaDaConta } from './mudaConta';

const tipos = [{ id: 'consulta', nome: 'Consulta', duracao_min: 45 }, { id: 'procedimento', nome: 'Procedimento', duracao_min: 30 }];
const c = { id: 'c1', paciente: { id: 'p1', nome: 'Nair Coelho' }, profissional_id: 'marina', tipo_id: 'consulta', sala_id: null, inicio: '2026-12-21T13:00:00Z', fim: '2026-12-21T13:45:00Z', situacao: 'finalizado', versao: 3 } as unknown as Compromisso;
const texto = (): string => document.body.textContent.replace(/\s+/g, ' ');
const botao = (diz: string): HTMLButtonElement => [...document.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith(diz))!;
const mostra = (diz: string): Promise<void> => vi.waitFor(() => { flushSync(); expect(texto()).toContain(diz); });
let tela: Record<string, unknown>;
const volta = vi.fn();
const gravou = (): unknown[] => pede.mock.calls.filter((x) => x[0] === 'PATCH').map((x) => x[2] as unknown);

beforeEach(() => {
  le.mockReset();
  pede.mockReset();
  volta.mockReset();
  pede.mockImplementation(async (_: string, _r: string, m: object) => ({ ...c, ...m, versao: 4 }));
  sessao.eu = { usuario: { id: 'ana' }, modulos: [], permissoes: ['EditarAgenda', 'EditarFinanceiro', 'VerFinanceiro'], clinica: { fuso: 'America/Sao_Paulo' } } as unknown as Eu;
  agenda.profissionais = ['marina', 'davi'].map((id) => ({ id, nome: id, curto: id === 'davi' ? 'Dr. Davi' : 'Dra. Marina', tipos, sala_id: null })) as unknown as Profissional[];
  agenda.tipos = tipos as unknown as typeof agenda.tipos;
  agenda.comps.set('c1', c);
  tela = mount(Ajusta, { target: document.body, props: { c, onvolta: volta } });
  flushSync();
});
afterEach(async () => {
  await unmount(tela);
  document.body.innerHTML = '';
});

it('diz o que muda e só grava depois do sim, com a saída no fim', async () => {
  le.mockResolvedValue({ muda: ['A conta passa de Consulta, R$ 400, para Procedimento, R$ 200.'], fica: ['R$ 200 pagos a mais ficam no pagamento, que tem recibo valendo.'], saidas: [{ id: 'devolver', diz: 'Devolva R$ 200 pelo Caixa.' }], escolhe_guia: false });
  botao('Procedimento').click();
  await mostra('Este atendimento já aconteceu.');
  expect(le.mock.calls.at(-1)![0]).toBe('/agenda/compromissos/c1/conta?tipo_id=procedimento');
  for (const t of ['A conta passa de Consulta', 'Fica como está', 'que tem recibo valendo', 'Devolva R$ 200 pelo Caixa.']) expect(texto()).toContain(t);
  expect(gravou()).toEqual([]);
  botao('Trocar').click();
  await mostra('Trocado.');
  expect(gravou()).toEqual([{ versao: 3, tipo_id: 'procedimento', conferido: true }]);
  expect(botao('Abrir o Caixa')).toBeTruthy();
  botao('Pronto').click();
  expect(volta).toHaveBeenCalled();
});

it('com a guia entregue, não troca antes de dizer o que fazer com ela', async () => {
  le.mockImplementation(async (r: string) => r.includes('guia=refaz') ? { muda: ['A guia sai da entrega de 20/12 ao Cedro.'], fica: [], saidas: [], escolhe_guia: false } : { muda: [], fica: ['A guia de Consulta já foi entregue ao Cedro em 20/12.'], saidas: [], escolhe_guia: true });
  botao('Procedimento').click();
  await mostra('já foi entregue ao Cedro');
  expect(botao('Trocar').disabled).toBe(true);
  botao('Fazer outra guia').click();
  await mostra('A guia sai da entrega');
  botao('Trocar').click();
  await vi.waitFor(() => expect(volta).toHaveBeenCalled());
  expect(gravou()).toEqual([{ versao: 3, tipo_id: 'procedimento', conferido: true, guia: 'refaz' }]);
});

it('quem atendeu se corrige, e desistir não grava nada', async () => {
  le.mockResolvedValue({ muda: ['O repasse passa de Dra. Marina para Dr. Davi.'], fica: [], saidas: [], escolhe_guia: false });
  const s = document.querySelector('select')!;
  s.value = 'davi';
  s.dispatchEvent(new Event('change', { bubbles: true }));
  await mostra('O repasse passa de Dra. Marina para Dr. Davi.');
  botao('Não trocar').click();
  await mostra('Quem atendeu');
  expect(document.querySelector('select')!.value).toBe('marina');
  expect(gravou()).toEqual([]);
});

it('o que a Silvea recusou só tem volta; o que caiu na rede se tenta de novo', async () => {
  le.mockRejectedValueOnce(new ErroApi(409, 'tem_evolucao', 'A evolução deste atendimento é de Dra. Marina.'));
  botao('Procedimento').click();
  await mostra('A evolução deste atendimento');
  expect(botao('Tentar de novo')).toBeUndefined();
  botao('Voltar').click();
  await mostra('Quem atendeu');
  le.mockRejectedValueOnce(new ErroApi(0, 'sem_conexao', 'Sem internet.'));
  botao('Procedimento').click();
  await mostra('Sem internet.');
  expect(botao('Tentar de novo')).toBeTruthy();
});

it('sem nada na conta, troca direto', async () => {
  le.mockResolvedValue({ muda: [], fica: [], saidas: [], escolhe_guia: false });
  botao('Procedimento').click();
  await vi.waitFor(() => expect(volta).toHaveBeenCalled());
  expect(gravou()).toHaveLength(1);
});

it('a pergunta leva quem paga do jeito que o servidor lê', () => {
  expect(perguntaDaConta({ convenio_id: null, particular: true }, null)).toBe('particular=true');
  expect(perguntaDaConta({ convenio_id: null, particular: false }, null)).toBe('da_ficha=true');
  expect(perguntaDaConta({ convenio_id: 'x', particular: false }, 'fica')).toBe('convenio_id=x&guia=fica');
});
