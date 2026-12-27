import { describe, expect, it } from 'vitest';
import type { Checagem, ItemInfusao } from '../nucleo/tipos';
import { agoraNa, cheia, faltaNoItem, gotas, horarios, leHora, mlh, novoItem, poltrona, preparo, quandoFoi, viasDe } from './conta';

const item = (id: string, p: Partial<ItemInfusao> = {}): ItemInfusao => ({ ...novoItem(id, { id: null, nome: id }), dose: '1 g', volume_ml: 100, minutos: 20, ...p });
const feito = (item_id: string, hora: string, p: Partial<Checagem> = {}): Checagem => ({ id: `${item_id}${hora}`, item_id, tipo: 'feito', hora, motivo: null, corrige: null, correcao: null, por: null, registrada_em: hora, corrigida: false, ...p });
const T = Date.parse('2026-12-21T12:30:00Z');

describe('folha de infusão', () => {
  it('conta gotas como o servidor', () => {
    expect(gotas(item('a'))).toBe(100);
    expect(mlh(item('a'))).toBe(300);
    expect(gotas(item('a', { via: 'im' }))).toBeNull();
    expect(gotas(item('a', { minutos: null }))).toBeNull();
    expect(faltaNoItem(item('a', { dose: ' ' }))).toBe('a dose');
    expect(faltaNoItem(item('a', { via: 'vo', volume_ml: null }))).toBe('');
  });
  it('a outra via não se oferece, mas a que já está na folha aparece e pede por onde', () => {
    expect(viasDe('ev')).toEqual(['ev', 'im', 'sc', 'vo']);
    expect(viasDe('outra')).toContain('outra');
    const i = item('a', { via: 'outra' });
    expect(preparo(i)).toContain('outra via');
    expect(faltaNoItem(i)).toBe('dizer por onde');
    expect(faltaNoItem({ ...i, observacao: 'No nariz' })).toBe('');
  });
  it('encadeia as bolsas e deixa a de só se precisar fora', () => {
    const l = [item('a'), item('s', { se_necessario: true }), item('b', { minutos: 60 }), item('c', { espera_min: 0, minutos: 10 })];
    const h = horarios('2026-12-21T12:30:00Z', l);
    expect(h[1]).toBeNull();
    expect((h[2]!.de - T) / 60_000).toBe(25);
    expect((h[3]!.de - T) / 60_000).toBe(85);
    expect(poltrona(l)).toBe(95);
    expect(horarios(null, l)).toEqual([null, null, null, null]);
  });
  it('a bolsa que corre sai do registro da enfermagem, não do previsto', () => {
    const f = { inicio: '2026-12-21T12:30:00Z', itens: [item('a'), item('b', { minutos: 60 })], checagens: [feito('a', '2026-12-21T12:40:00Z')] };
    const x = agoraNa(f, T + 20 * 60_000);
    expect(x.corre).toMatchObject({ resta: 10, nivel: cheia(100) / 2 });
    expect(x.proxima!.item.id).toBe('b');
    expect(agoraNa(f, T + 40 * 60_000)).toMatchObject({ corre: null, proxima: { atraso: 15 } });
    // Corrigido para não feito: nada corre.
    const c = [feito('a', '2026-12-21T12:40:00Z', { corrigida: true }), feito('a', '2026-12-21T12:40:00Z', { id: 'z', tipo: 'nao_feito' })];
    expect(agoraNa({ ...f, checagens: c }, T + 20 * 60_000).corre).toBeNull();
  });
  it('lê a hora e sabe quando é de ontem', () => {
    expect(leHora('0956')).toBe(596);
    expect(leHora('24:00')).toBeNull();
    expect(quandoFoi(1430, 10)).toBe('ontem');
    expect(quandoFoi(620, 610)).toBe('futuro');
    expect(quandoFoi(600, 610)).toBe('hoje');
  });
});
