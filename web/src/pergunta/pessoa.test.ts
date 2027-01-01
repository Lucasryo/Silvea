import { expect, it, vi } from 'vitest';

const le = vi.fn(async (u: string) => (u.startsWith('/devedores') ? { itens: [{ paciente_id: 'p1', soma: 15000, dias: 40, contas: [{}, {}] }] } : { id: 'p1', nome: 'Nair Coelho', proximo: null }));
const pede = vi.fn(async (..._a: unknown[]) => ({}));
vi.mock('../nucleo/api', () => ({ busca: () => '', le, pede, recado: (e: Error) => e.message }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn() } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { hoje: '2026-12-21', fuso: 'America/Sao_Paulo', sistema: {}, pode: () => true, tem: () => true } }));
vi.mock('../agenda/estado.svelte', () => ({ agenda: { prof: () => undefined } }));
const { responde } = await import('./pessoa');

it('quanto a pessoa deve se pergunta só dela: a fila inteira tem teto, e quem fica fora parecia não dever', async () => {
  const r = await responde({ quer: 'deve', quem: '' }, { id: 'p1', nome: 'Nair Coelho' });
  expect(r.frase.replace(/\s/g, ' ')).toBe('Nair deve R$ 150.');
  expect(le.mock.calls.map(([u]) => u)).toEqual(['/pacientes/p1', '/devedores?paciente=p1']);
});

it('alergia contada na conversa: diz que não registrou, e um toque registra uma vez só', async () => {
  le.mockImplementation(async (u: string) => (u.endsWith('/alergias') ? { itens: [{ substancia: 'Dipirona' }], perguntada: null } : { id: 'p1', nome: 'Nair Coelho', proximo: null }) as never);
  const r = await responde({ quer: 'anota', quem: '', alergias: ['penicilina', 'dipirona'] }, { id: 'p1', nome: 'Nair Coelho' });
  expect(r.frase).toBe('Ainda não registrei a alergia.');
  expect(r.linhas.map((x) => x.nome)).toEqual(['Registrar penicilina na ficha']);
  expect(pede).not.toHaveBeenCalled();
  r.linhas[0]!.vai!();
  r.linhas[0]!.vai!();
  const ids = pede.mock.calls.map((c) => (c[2] as { id: string; substancia: string }));
  expect(new Set(ids.map((x) => x.id)).size).toBe(1);
  expect([pede.mock.calls[0]![1], ids[0]!.substancia]).toEqual(['/pacientes/p1/alergias', 'Penicilina']);
});
it('a que já está na ficha se diz assim', async () => {
  const r = await responde({ quer: 'anota', quem: '', alergias: ['dipirona'] }, { id: 'p1', nome: 'Nair Coelho' });
  expect([r.frase, r.linhas]).toEqual(['A alergia a dipirona já está na ficha de Nair.', []]);
});
