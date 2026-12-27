import { expect, it, vi } from 'vitest';

const c = (id: number, dia: string, quem: string, situacao: string) => ({ id: `c${id}`, inicio: `${dia}T10:00:00-03:00`, fim: `${dia}T10:30:00-03:00`, situacao, profissional_id: 'd', tipo_id: 't', paciente: { id: quem, nome: quem } });
const semana = [...Array.from({ length: 7 }, (_, i) => c(i, i < 3 ? '2026-12-15' : '2026-12-16', `Pessoa ${i % 6}`, 'faltou')), c(8, '2026-12-16', 'Pessoa 8', 'finalizado'), c(9, '2026-12-16', 'Pessoa 8', 'finalizado')];
vi.mock('../nucleo/api', () => ({ busca: () => '', le: vi.fn(async (u: string) => (u.startsWith('/agenda') ? { compromissos: semana, profissionais: [{ id: 'd', nome: 'Dr. Davi Arantes', curto: 'Dr. Davi' }] } : { itens: [] })) }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn() } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { hoje: '2026-12-21', minuto: 620, fuso: 'America/Sao_Paulo', agora: Date.parse('2026-12-21T13:20:00Z'), areas: ['medica'], pode: () => true, tem: () => true, eu: { usuario: { id: 'bia', profissional_id: null } }, sistema: {} } }));
vi.mock('../agenda/estado.svelte', () => ({ agenda: { profissionais: [], tipos: [], prof: () => undefined, nomeTipo: () => 'Consulta', busca: vi.fn(), buscaCatalogo: vi.fn(), doDia: () => [] } }));
const { responde } = await import('./responde');

it('a lista de vários dias se abre inteira ali, e não num dia só', async () => {
  const r = await responde('quem faltou na semana passada?');
  if (!r || r === 'sem_acesso') throw new Error('não respondeu');
  expect(r.frase).toMatch(/^7 faltas /);
  expect(r.sub).toBe('De 6 pacientes. 2 atendimentos foram feitos.');
  expect([r.linhas.length, r.mais, r.resto?.length, r.abre]).toEqual([5, 2, 2, undefined]);
});
it('de um dia só, abre a agenda daquele dia', async () => {
  const r = await responde('quem faltou ontem?');
  expect(r).toMatchObject({ abre: expect.any(Function) });
});
it('conta atendimento, e diz de quantas pessoas', async () => {
  const r = await responde('quantos atendimentos na semana passada?');
  expect(r).toMatchObject({ frase: expect.stringMatching(/^2 atendimentos /), sub: 'De 1 paciente.' });
});
