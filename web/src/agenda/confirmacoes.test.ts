import { beforeEach, expect, it, vi } from 'vitest';

type Ouvinte = (d: unknown) => void;
const ouve: Record<string, Ouvinte[]> = {};
const le = vi.fn();
vi.mock('../nucleo/api', () => ({ le, pede: vi.fn(), recado: String }));
vi.mock('../nucleo/avisos.svelte', () => ({ avisos: { ruim: vi.fn() } }));
vi.mock('../nucleo/sessao.svelte', () => ({
  sessao: { hoje: '2026-12-21', fuso: 'America/Sao_Paulo' },
  aoVivo: { ouve: (t: string, f: Ouvinte) => ((ouve[t] ??= []).push(f), () => (ouve[t] = ouve[t]!.filter((x) => x !== f))) },
}));

const avisa = (t: string, d: unknown = {}): void => ouve[t]?.forEach((f) => f(d));
const horario = (id: string, situacao: string, dia = '2026-12-22') => ({ id, situacao, inicio: `${dia}T13:00:00Z`, versao: 2 });
let para: () => void;

beforeEach(async () => {
  vi.resetModules();
  vi.useFakeTimers();
  for (const t of Object.keys(ouve)) delete ouve[t];
  le.mockReset().mockResolvedValue({ itens: [{ compromisso_id: 'falta' }] });
  const { confirmacoes } = await import('./confirmacoes.svelte');
  para = confirmacoes.mostra('2026-12-21', '2026-12-25');
  await vi.advanceTimersByTimeAsync(0);
  le.mockClear();
});

it('chegada, entrada, saída e outro mês não mexem na fila: nenhum pedido', async () => {
  for (let i = 0; i < 100; i++) {
    avisa('compromisso', i % 4 ? horario(`c${i}`, ['chegou', 'em_atendimento', 'finalizado'][i % 3]!) : horario(`c${i}`, 'marcado', '2027-01-20'));
    await vi.advanceTimersByTimeAsync(1000);
  }
  expect(le).toHaveBeenCalledTimes(0);
});
it.each([
  ['quem estava na fila confirmou', 'compromisso', horario('falta', 'confirmado')],
  ['quem estava na fila mudou para outro mês', 'compromisso', horario('falta', 'marcado', '2027-01-20')],
  ['alguém foi marcado nestes dias', 'compromisso', horario('novo', 'marcado')],
  ['outra pessoa pediu', 'mudou', { tipo: 'confirmacao' }],
  ['a mensagem foi aprovada', 'mudou', { tipo: 'mensagem' }],
  ['a ligação voltou', 'recarregue', {}],
])('%s: relê uma vez', async (_, tipo, d) => {
  for (let i = 0; i < 5; i++) avisa(tipo, d);
  await vi.advanceTimersByTimeAsync(1000);
  expect(le).toHaveBeenCalledTimes(1);
});
it('com leitura a caminho, ou que falhou, na dúvida relê', async () => {
  le.mockRejectedValueOnce(new Error('sem rede'));
  avisa('recarregue');
  await vi.advanceTimersByTimeAsync(1000);
  avisa('compromisso', horario('outro', 'chegou'));
  await vi.advanceTimersByTimeAsync(1000);
  expect(le).toHaveBeenCalledTimes(2);
});
it('fechou a tela, parou de ouvir', async () => {
  para();
  avisa('compromisso', horario('novo', 'marcado'));
  await vi.advanceTimersByTimeAsync(1000);
  expect(le).toHaveBeenCalledTimes(0);
});
