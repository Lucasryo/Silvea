import { beforeEach, describe, expect, it, vi } from 'vitest';

const pessoas = [{ id: 'n', nome: 'Nair Coelho', nome_social: null, nascimento: '1968-05-14' }, { id: 'b', nome: 'Bruno Lacerda', nome_social: null, nascimento: null }, { id: 'n2', nome: 'Nair Alves', nome_social: null, nascimento: null }];
const le = vi.fn(async (u: string) => ({ itens: pessoas.filter((p) => p.nome.toLowerCase().includes(decodeURIComponent(u.split('=')[1]!))) }));
vi.mock('../nucleo/api', () => ({ le }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn() } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { pode: () => true } }));
vi.mock('../faz/mundo', () => ({ quemAberto: async () => null }));
const { quemE } = await import('./quem');

describe('de quem se fala', () => {
  beforeEach(() => void le.mockClear());
  const nair = { id: 'n', nome: 'Nair Coelho' };
  it('quem foi apontado vale sobre o nome, e a marca não passa para a próxima frase', async () => {
    const q = await quemE('nair', { ...nair, apontado: true });
    expect(q).toEqual(nair);
    expect(le).not.toHaveBeenCalled();
    // A conversa guarda quem veio daqui: a pergunta seguinte, de outra pessoa, tem que achar a outra.
    expect(await quemE('bruno', q as typeof nair)).toEqual({ id: 'b', nome: 'Bruno Lacerda' });
  });
  it('nome repetido: fica quem está na conversa, ou pergunta qual', async () => {
    expect(await quemE('nair', nair)).toEqual(nair);
    const q = await quemE('nair', { id: 'b', nome: 'Bruno Lacerda' });
    expect(q).toMatchObject({ frase: 'Qual Nair?', linhas: [{ quem: nair }, { quem: { id: 'n2' } }] });
  });
  it('sobrenome que não bate e nome pela metade não respondem por outra pessoa', async () => {
    expect(await quemE('bruno souza', null)).toMatchObject({ frase: 'Não achei Bruno souza no cadastro.', linhas: [{ quem: { id: 'b' } }] });
    expect(await quemE('nai', null)).toMatchObject({ frase: 'Não achei Nai no cadastro.', linhas: [{ quem: nair }, { quem: { id: 'n2' } }] });
  });
  it('sem nome vale quem está na conversa; sem ninguém, nulo', async () => {
    expect(await quemE('', nair)).toEqual(nair);
    expect(await quemE('', null)).toBeNull();
    expect(await quemE('zeca', nair)).toMatchObject({ linhas: [] });
  });
});
