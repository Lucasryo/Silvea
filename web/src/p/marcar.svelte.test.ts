// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { chama } = vi.hoisted(() => ({ chama: vi.fn() }));
vi.mock('./porta', async (o) => ({ ...(await o<object>()), chama }));

import { diaDaSemana, somaDias } from '../nucleo/tempo';
import type { Clinica } from '../nucleo/tipos';
import type { Vaga } from './marca';
import Marcar from './Marcar.svelte';
import type { Marcar as Inicial } from './tipos';

const HOJE = '2026-12-21';
const pessoa = (id: string) => ({ id, nome: `Pessoa ${id}` });
const inicial = (n: number) => ({ tipos: [{ id: 'consulta', nome: 'Consulta', duracao_min: 30, preparo: null, profissionais: Array.from({ length: n }, (_, i) => pessoa(String(i))) }], marcados: [] }) as unknown as Inicial;
/** O servidor de mentira segue o de verdade: a janela pedida, até 60 dias daqui, e as primeiras 60 vagas. */
function agenda(livres: (dia: string) => number, pessoas = 1): void {
  chama.mockImplementation(async (_m: string, _u: string, q: { de: string; dias?: number }) => {
    const itens: Vaga[] = [];
    for (let i = 0; i < (q.dias ?? 7); i++) {
      const dia = somaDias(q.de, i);
      if (dia > somaDias(HOJE, 60)) break;
      for (let k = 0; k < livres(dia); k++) for (let p = 0; p < pessoas; p++) {
        const h = new Date(Date.parse(`${dia}T11:00:00Z`) + k * 1_800_000).toISOString();
        itens.push({ profissional_id: String(p), inicio: h, fim: h });
      }
    }
    return { itens: itens.slice(0, 60) };
  });
}
let tela: Record<string, unknown> | undefined;
const dias = (): string[] => [...document.querySelectorAll('.dia .data b')].map((b) => b.textContent);
const abre = async (pessoas = 1): Promise<void> => {
  tela = mount(Marcar, { target: document.body, props: { clinica: { nome: 'Lumiar', fuso: 'America/Sao_Paulo' } as unknown as Clinica, nome: 'Nair', inicial: inicial(pessoas) } });
  await vi.waitUntil(() => { flushSync(); return chama.mock.calls.length > 0 && !document.querySelector('.olhando'); });
};
beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'], now: new Date(`${HOJE}T13:20:00Z`) });
  vi.stubGlobal('scrollTo', () => {});
  chama.mockReset();
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('agenda cheia se descobre em dois pedidos, e não em nove', async () => {
  agenda(() => 0);
  await abre();
  expect(document.body.textContent).toContain('Não há horário livre nos próximos dois meses');
  expect(chama).toHaveBeenCalledTimes(2);
});
it('quem atende pouco mostra todos os dias, até o último do prazo', async () => {
  agenda((d) => (d === somaDias(HOJE, 50) || d === somaDias(HOJE, 60) ? 2 : 0));
  await abre();
  expect(dias()).toHaveLength(2);
  expect(chama).toHaveBeenCalledTimes(2);
});
it('com vaga na primeira semana continua um pedido só, igual ao de sempre', async () => {
  agenda((d) => (diaDaSemana(d) % 6 ? 4 : 0));
  await abre();
  expect(dias()).toHaveLength(5);
  expect(chama).toHaveBeenCalledTimes(1);
  expect(chama.mock.calls[0]![2]).toEqual({ tipo_id: 'consulta', de: HOJE });
});
it('resposta cortada nunca pula dia: nem com um dia só enchendo a conta', async () => {
  agenda((d) => (diaDaSemana(d) % 6 ? 16 : 0), 8);
  await abre(8);
  expect(dias()).toEqual(['21', '22', '23']);
});
