import { describe, expect, it, vi } from 'vitest';

const ficha = (o: object) => ({ id: 'n', nome: 'Nair Coelho', perguntada: null, alergias: [], em_uso: [], avisos: [], ...o });
let dela: object | null = null;
const le = vi.fn(async (u: string) => (u.startsWith('/pacientes?') ? { itens: u.includes('nair') ? [{ id: 'n', nome: 'Nair Coelho', nome_social: null, nascimento: null }] : [] } : { itens: [{ id: 'x', nome: 'Amoxicilina 500 mg', unidade: 'cápsula' }], substancias: [], listas: [], tipo: 'antibiotico', paciente: u.includes('paciente_id=n') ? dela : null }));
vi.mock('../nucleo/api', () => ({ le, busca: (o: Record<string, string | undefined>) => `?${Object.entries(o).filter(([, v]) => v).map(([k, v]) => `${k}=${v}`).join('&')}` }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn() } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { pode: () => true, areas: ['medica'], fuso: 'America/Sao_Paulo' } }));
vi.mock('../faz/mundo', () => ({ quemAberto: async () => null }));
const { responde } = await import('./remedio');

describe('dose de remédio com a pessoa dita', () => {
  const dose = (quem: string, de: { id: string; nome: string } | null = null) => responde({ quer: 'dose', nome: 'amoxicilina', quem }, de);
  it('o aviso da ficha vem na frente, e a dose nunca', async () => {
    dela = ficha({ alergias: [{ substancia: 'penicilina', informada: false }], avisos: [{ tipo: 'alergia', texto: 'Nair tem alergia a penicilina, e amoxicilina é da mesma família.', trava: true }] });
    const r = await dose('nair');
    expect(r).toMatchObject({ cuidado: true, frase: 'Nair tem alergia a penicilina, e amoxicilina é da mesma família.', quem: { id: 'n' } });
    expect(r.sub).toContain('quem define é você');
    expect(JSON.stringify([r.frase, r.sub])).not.toMatch(/\d ?mg/);
  });
  it('vale também para a ficha aberta, e para alergia a outra coisa', async () => {
    dela = ficha({ alergias: [{ substancia: 'látex', informada: false }] });
    expect(await dose('', { id: 'n', nome: 'Nair Coelho' })).toMatchObject({ cuidado: true, frase: 'Nair tem alergia a látex.' });
  });
  it('ninguém perguntou de alergia: isso também é dito', async () => {
    dela = ficha({});
    expect((await dose('nair')).sub).toMatch(/^Ninguém perguntou de alergia ainda\./);
  });
  it('sem pessoa nenhuma, só o catálogo e a bula', async () => {
    expect(await dose('')).toMatchObject({ cuidado: false, frase: 'A dose de Amoxicilina quem define é você.' });
    expect((await dose('sinusite')).sub).toMatch(/^Não achei Sinusite no cadastro/);
  });
});
