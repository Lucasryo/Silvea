import { describe, expect, it } from 'vitest';
import { hora } from '../nucleo/tempo';
import { dona } from './contextos';
import { ajuste, entende } from './entende';

/** Hoje é segunda, 21/12/2026, 10:20. */
const le = (t: string) => entende(t, dona).passos.map((p) => [p.faz, p.quem?.v, p.dia?.v.slice(5), p.hora && hora(p.hora.v), p.valor && p.valor.v / 100, p.sobrou, Boolean(p.hora?.palpite || p.dia?.palpite)].filter((x) => x !== undefined && x !== false));

describe('quem se corrige no meio da frase', () => {
  it.each([
    ['marca consulta pra Helena Prado com a Dra. Marina dia 13/01 às 16h, não, às 17h', ['marcar', 'Helena Prado', '01-13', '17:00']],
    ['marca a Nair amanhã às 10h, aliás, às 11h', ['marcar', 'Nair', '12-22', '11:00']],
    ['marca a Nair amanhã às 10h digo às 11h', ['marcar', 'Nair', '12-22', '11:00']],
    ['marca a Nair amanhã às 16h30, ou melhor, 17h', ['marcar', 'Nair', '12-22', '17:00']],
    ['marca a Nair amanhã às 16h30, aliás 17', ['marcar', 'Nair', '12-22', '17:00']],
    ['marca a Nair amanhã, não, quarta às 10h', ['marcar', 'Nair', '12-23', '10:00']],
    ['marca a Nair amanhã às 10h, não, na quarta', ['marcar', 'Nair', '12-23', '10:00']],
    ['marca a Nair amanhã às 10h, quer dizer, quarta às 11h', ['marcar', 'Nair', '12-23', '11:00']],
    ['marca a Nair dia 28/12, desculpa, dia 29/12 às 10h', ['marcar', 'Nair', '12-29', '10:00']],
    ['marca a Nair amanhã às 10h, não, marca às 11h', ['marcar', 'Nair', '12-22', '11:00']],
    ['marca a Nair amanhã às 9h, não, às 10h, aliás, às 11h', ['marcar', 'Nair', '12-22', '11:00']],
    ['remarca a Joana de amanhã 14h para dia 29 às 15h, não, às 16h', ['remarcar', 'Joana', '12-29', '16:00']],
    ['marca a Nair, não, a Rosa amanhã às 10h', ['marcar', 'Rosa', '12-22', '10:00']],
    ['marca a Nair com a Marina, aliás, com o Davi amanhã às 10h', ['marcar', 'Nair', '12-22', '10:00']],
    ['recebe 350, não, 400 da Nair', ['receber', 'Nair', 400]],
    ['recebe 350 reais da Nair, aliás, 400', ['receber', 'Nair', 400]],
  ])('%s', (t, quer) => expect(le(t)).toEqual([quer]));
  it('o médico trocado é o segundo', () => expect(entende('marca a Nair com a Marina, aliás, com o Davi amanhã às 10h', dona).passos[0]!.prof?.v).toBe('p-davi'));
  it('os dias do atestado e o atraso também', () => {
    expect(entende('atestado de 2 dias, não, 3 dias pra Nair', dona).passos[0]).toMatchObject({ dias: { v: 3 }, quem: { v: 'Nair' } });
    expect(entende('vou atrasar 20 minutos, aliás 30', dona).passos[0]).toMatchObject({ minutos: { v: 30 } });
  });
  it('dito sem pausa, ou negando a segunda, pede para conferir', () => {
    expect(le('marca a Nair amanhã às 16h não às 17h')).toEqual([['marcar', 'Nair', '12-22', '17:00', true]]);
    expect(le('marca a Nair amanhã às 17h, não às 16h')).toEqual([['marcar', 'Nair', '12-22', '17:00', true]]);
  });
  it('correção que não se sabe o que troca fica à vista, e o pedido espera', () => {
    expect(entende('marca a Nair amanhã às 10h, aliás, vou pensar', dona).passos[0]?.sobrou).toMatch(/vou pensar/);
  });
  it('recado fica como foi dito, e na tarefa só o prazo muda', () => {
    expect(entende('avisa a Bia que a Nair vem às 10h, não, às 11h', dona).passos[0]?.texto?.v).toBe('A Nair vem às 10h, não, às 11h');
    expect(entende('me lembra de ligar pro Caio às 15h, não, às 16h', dona).passos[0]?.texto?.v).toBe('Ligar pro Caio às 16h');
  });
  it('no cartão que já está aberto', () => expect(ajuste('às 15h, não, às 16h', dona)).toMatchObject({ hora: { v: 960 } }));
  it('"não" que não corrige continua onde estava', () => {
    expect(le('desmarca a Nair, não vem amanhã')[0]!.slice(0, 2)).toEqual(['desmarcar', 'Nair']);
    expect(entende('amanhã não atendo', dona).passos[0]).toMatchObject({ faz: 'bloquear' });
    expect(entende('não marca a Nair amanhã', dona).passos).toEqual([]);
  });
});
