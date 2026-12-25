import { describe, expect, it } from 'vitest';
import { recepcao } from './contextos';
import { ajuste, entende } from './entende';
import { daCasa, faz } from './especialidade';

describe('especialidade', () => {
  it.each([
    ['cardiologista', ['Cardiologia'], 'Cardiologia'], ['cardio', ['Cardiologia'], 'Cardiologia'], ['ortopedista', ['Clínica médica', 'Ortopedia e traumatologia'], 'Ortopedia e traumatologia'],
    ['pediatra', ['Pediatria'], 'Pediatria'], ['psiquiatra', ['Psiquiatria'], 'Psiquiatria'], ['clínico geral', ['Clínica médica'], 'Clínica médica'], ['dermato', ['Dermatologia'], 'Dermatologia'],
    ['cardiologista', ['Clínica médica'], null], ['neurologista', ['Neurocirurgia'], null], ['ortopedista', [], null], ['cirurgião vascular', ['Cirurgia vascular'], 'Cirurgia vascular'],
    ['cirurgião vascular', ['Cirurgia plástica'], null], ['psicóloga', ['Psiquiatria'], null],
  ])('%s em %j', (dito, lista, e) => expect(faz(dito, lista)).toBe(e));
  it('quem é da casa não precisa estar escrito na ficha', () => {
    expect(daCasa('nutricionista', ['nutricao'])).toBe(true);
    expect(daCasa('cardiologista', ['nutricao'])).toBe(false);
  });
  it('a frase do balcão: nome, dia sem ano, tipo e especialidade', () => {
    const { passos } = entende('Marca Lucas para o dia 18/10, consulta com cardiologista', recepcao);
    expect(passos).toHaveLength(1);
    expect(passos[0]).toMatchObject({ faz: 'marcar', quem: { v: 'Lucas' }, dia: { v: '2027-10-18' }, tipo: { v: 't-consulta' }, area: { v: 'cardiologista' } });
    expect(passos[0]!.sobrou).toBeUndefined();
  });
  it.each([
    'marca o lucas com o cardiologista dia 18/10 às 15h', 'marcar consulta com a cardiologista para Lucas amanhã às 10', 'agendar cardiologista para o Lucas na sexta de manhã',
  ])('%s', (f) => expect(entende(f, recepcao).passos[0]).toMatchObject({ faz: 'marcar', quem: { v: 'Lucas' }, area: { v: 'cardiologista' } }));
});
describe('ajuste do que já está na mesa', () => {
  it.each([
    ['muda para as 15h', { hora: { v: 900 } }], ['às 16', { hora: { v: 960 } }], ['na sexta', { dia: { v: '2026-12-25' } }], ['não, melhor quinta às 9', { dia: { v: '2026-12-24' }, hora: { v: 540 } }],
    ['com o Dr. Davi', { prof: { v: 'p-davi' } }], ['é retorno', { tipo: { v: 't-retorno' } }], ['pode ser de manhã', { turno: { v: { ate: 720 } } }], ['passa para amanhã no mesmo horário', { dia: { v: '2026-12-22' } }], ['com o ortopedista', { area: { v: 'ortopedista' } }],
  ])('%s', (f, e) => expect(ajuste(f, recepcao)).toMatchObject(e as object));
  it.each(['marca a Rosa às 15h', 'quanto entrou hoje', 'manda um recado para a Bia', 'obrigada', 'sim'])('%s não é ajuste', (f) => expect(ajuste(f, recepcao)).toBeNull());
});
