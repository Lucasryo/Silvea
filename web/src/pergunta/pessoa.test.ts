import { expect, it, vi } from 'vitest';

const le = vi.fn(async (u: string) => (u.startsWith('/devedores') ? { itens: [{ paciente_id: 'p1', soma: 15000, dias: 40, contas: [{}, {}] }] } : { id: 'p1', nome: 'Nair Coelho', proximo: null }));
vi.mock('../nucleo/api', () => ({ busca: () => '', le }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn() } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { hoje: '2026-12-21', fuso: 'America/Sao_Paulo', sistema: {}, pode: () => true, tem: () => true } }));
vi.mock('../agenda/estado.svelte', () => ({ agenda: { prof: () => undefined } }));
const { responde } = await import('./pessoa');

it('quanto a pessoa deve se pergunta só dela: a fila inteira tem teto, e quem fica fora parecia não dever', async () => {
  const r = await responde({ quer: 'deve', quem: '' }, { id: 'p1', nome: 'Nair Coelho' });
  expect(r.frase.replace(/\s/g, ' ')).toBe('Nair deve R$ 150.');
  expect(le.mock.calls.map(([u]) => u)).toEqual(['/pacientes/p1', '/devedores?paciente=p1']);
});
