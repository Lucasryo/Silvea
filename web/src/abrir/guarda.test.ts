import { beforeEach, describe, expect, it, vi } from 'vitest';
import { doAparelho, esqueceRascunho, guardaNoAparelho, jaCriada, lembraCriada, nada } from './guarda';

const DIA = 86_400_000, HOJE = 1_800_000_000_000;
const loja = (): Storage => {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k), tudo: () => [...m.values()].join() } as unknown as Storage;
};
beforeEach(() => vi.stubGlobal('localStorage', loja()));

describe('o que o aparelho lembra da abertura', () => {
  const f = { ...nada(), area: 'odonto' as const, nome: 'Clínica Cedro', pessoa: 'Lia Prado', email: 'lia@cedro.exemplo', telefone: '(11) 90000-0000' };
  it('fechou a aba e voltou outro dia: o que é da clínica continua escrito, e contato não fica guardado', () => {
    guardaNoAparelho('', f, HOJE);
    expect(doAparelho('', HOJE + 6 * DIA)).toMatchObject({ area: 'odonto', nome: 'Clínica Cedro', pessoa: 'Lia Prado' });
    expect((localStorage as unknown as { tudo: () => string }).tudo()).not.toMatch(/cedro\.exemplo|90000/);
    expect(doAparelho('', HOJE + 8 * DIA)).toBeNull();
  });
  it('o rascunho é do convite dele, e o segredo do convite não fica no aparelho', () => {
    guardaNoAparelho('segredo-do-convite', f, HOJE);
    expect(doAparelho('', HOJE)).toBeNull();
    expect(doAparelho('outro', HOJE)).toBeNull();
    expect(doAparelho('segredo-do-convite', HOJE)?.nome).toBe('Clínica Cedro');
    expect((localStorage as unknown as { tudo: () => string }).tudo()).not.toContain('segredo');
  });
  it('sem nada escrito não guarda, e apagou é apagado', () => {
    guardaNoAparelho('', { ...nada(), area: 'fono' }, HOJE);
    expect(doAparelho('', HOJE)).toBeNull();
    guardaNoAparelho('', f, HOJE);
    esqueceRascunho();
    expect(doAparelho('', HOJE)).toBeNull();
  });
  it('a clínica que nasceu aqui é lembrada por trinta dias', () => {
    lembraCriada({ slug: 'cedro', nome: 'Clínica Cedro' }, HOJE);
    expect(jaCriada(HOJE + 29 * DIA)).toEqual({ slug: 'cedro', nome: 'Clínica Cedro' });
    expect(jaCriada(HOJE + 31 * DIA)).toBeNull();
  });
  it('aparelho que não guarda, ou guarda estragada, não atrapalha', () => {
    localStorage.setItem('silvea.abrir.rascunho', '{torto');
    expect(doAparelho('', HOJE)).toBeNull();
    vi.stubGlobal('localStorage', { getItem: () => { throw new Error('não'); }, setItem: () => { throw new Error('não'); } });
    expect(() => guardaNoAparelho('', f, HOJE)).not.toThrow();
    expect(jaCriada(HOJE)).toBeNull();
  });
});
