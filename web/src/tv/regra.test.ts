import { describe, expect, it } from 'vitest';
import { novas, separa, type Ligada, type NaTela } from './regra';
import { falado } from './som';

const agora = Date.parse('2026-12-21T13:20:00Z');
const c = (id: string, nome: string, minutos: number): NaTela => ({ id, nome, sala: 'Sala 1', profissional: 'Dra. Marina', quando: new Date(agora - minutos * 60_000).toISOString() });
const t = (...chamadas: NaTela[]): Ligada => ({ ligada: true, id: 't', nome: 'Recepção', recado: null, clinica: 'Lumiar', fuso: 'America/Sao_Paulo', agora: '', porta: '', chamadas });

describe('televisão da sala', () => {
  it('põe no centro só quem foi chamado há pouco, e não repete a mesma pessoa', () => {
    const x = separa(t(c('3', 'Nair C.', 0), c('2', 'Nair C.', 2), c('1', 'Rosa A.', 9)), agora);
    expect(x.vez?.id).toBe('3');
    expect(x.outras.map((o) => o.nome)).toEqual(['Rosa A.']);
    expect(separa(t(c('1', 'Rosa A.', 9)), agora).vez).toBeNull();
  });
  it('anuncia em ordem o que ainda não anunciou, e cala o que é antigo', () => {
    expect(novas(t(c('3', 'Nair C.', 0), c('2', 'Otto P.', 0.5), c('1', 'Rosa A.', 9)), new Set(['x']), agora).map((n) => n.id)).toEqual(['2', '3']);
    expect(novas(t(c('3', 'Nair C.', 0)), new Set(['3']), agora)).toEqual([]);
  });
  it('fala o nome e para onde ir', () => {
    expect(falado('Nair C.', 'Consultório 2', 'Dra. Marina')).toBe('Nair C. Consultório 2.');
    expect(falado('Nair', null, 'Dra. Marina')).toBe('Nair. Com Dra. Marina.');
  });
});
