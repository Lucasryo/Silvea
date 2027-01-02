import { describe, expect, it, vi } from 'vitest';

vi.mock('../areas/palavras.svelte', () => ({ pal: { dono: 'paciente', um: 'paciente', Dono: 'Paciente' } }));
const { errado, errados, horasDe } = await import('./certo');

/** As mesmas respostas do teste de `servidor/crates/documentos/src/certo.rs`. */
describe('o que se confere antes de emitir', () => {
  it.each([
    ['hora de chegada', '25:99'],
    ['Hora de saída', '24:00'],
    ['hora de saída', 'depois do almoço'],
    ['hora de chegada', '8:5'],
    ['hora do óbito', '25:10'],
    ['horário do exame', 'às 10:75'],
    ['dias de afastamento', '-3 dias'],
    ['dias de afastamento', '0'],
    ['dias de afastamento', '0 dias'],
    ['dias de afastamento', '2,5 dias'],
    ['dias de afastamento', '9999'],
    ['dias de afastamento', 'alguns'],
    ['dias de repouso', '-1'],
    ['quantidade de atendimentos', '0'],
    ['dias de tratamento', '-2'],
    ['data da vacinação', '31/02/2026'],
    ['data de validade', '13/2027'],
    ['data da reavaliação', '45/13'],
    ['data do exame', '2026-02-30'],
    ['data do exame', 'dia 30 de fevereiro'],
    ['data do exame', '29 de fevereiro de 2027'],
    ['nascimento', '31/04/1980'],
    ['nascimento', '01/01/0001'],
    ['CPF', '123'],
    ['CPF do tutor', '529.982.247-26'],
    ['CPF do responsável', '111.111.111-11'],
  ])('não sai: %s, %s', (c, v) => expect(errado(c, v)).not.toBe(''));
  it.each([
    ['hora de chegada', '08:00'],
    ['hora de chegada', '8h'],
    ['hora de saída', '8h30'],
    ['hora de saída', 'às 23:59'],
    ['hora do óbito', 'por volta das 3h'],
    ['hora da reavaliação', 'em 48h'],
    ['horário', 'a combinar'],
    ['dias de afastamento', '1 dia'],
    ['dias de afastamento', '3 (três) dias'],
    ['dias de afastamento', 'três dias'],
    ['dias de afastamento', '365'],
    ['dias, horários e duração', 'segundas às 10:00, 50 minutos'],
    ['dias seguintes', 'sem sol e muita água'],
    ['data da vacinação', '28/02/2026'],
    ['data de nascimento', '29/02/2024'],
    ['data de validade', '12/2027'],
    ['data da reavaliação', 'em 30 dias'],
    ['data da reavaliação', 'a combinar'],
    ['data do exame', 'dia 3 de março de 2027'],
    ['instrumentos e datas', 'escala, em 10/12'],
    ['motivo', 'queda em 31/02/2026, às 25:99'],
    ['dose', '0,5 ml'],
    ['CPF', '529.982.247-25'],
    ['CPF do tutor', '52998224725'],
    ['CPF do responsável', 'não tem'],
  ])('passa: %s, %s', (c, v) => expect(errado(c, v)).toBe(''));
  it('a saída vem depois da chegada', () => {
    const par = (a: string, b: string) => errados('Das [hora de chegada] às [Hora de saída].', (c) => (c.startsWith('hora') ? a : b));
    expect(par('10:00', '09:00')).toEqual({ 'hora de saida': 'A saída precisa ser depois da chegada.' });
    expect(par('10:00', '10:00')).not.toEqual({});
    expect(par('9h', '10:00')).toEqual({});
    expect(errados('Só a [hora de saída].', () => '09:00')).toEqual({});
  });
  it('chegada e saída nunca oferecem a mesma hora, e o que se oferece passa na conferência', () => {
    const o = { visita: null, chegada: '', saida: '', agora: '10:20' };
    expect([horasDe('hora de chegada', o), horasDe('hora de saída', o)], 'sem horário de hoje, a chegada a pessoa diz').toEqual([[], ['10:20']]);
    const visita = { chegou: '09:02', marcado: '09:00', terminou: '09:41' };
    expect([horasDe('hora de chegada', { ...o, visita }), horasDe('hora de saída', { ...o, visita })]).toEqual([['09:02', '09:00'], ['09:41', '10:20']]);
    expect(horasDe('hora de saída', { ...o, chegada: '10:20' }), 'chegou agora: ainda não há saída para oferecer').toEqual([]);
    expect(horasDe('hora de saída', { ...o, visita, chegada: '10:00' })).toEqual(['10:20']);
    expect(horasDe('hora de chegada', { ...o, visita: { marcado: '11:00' } }), 'horário que ainda não chegou não é chegada').toEqual([]);
    expect(horasDe('hora de chegada', { ...o, so: true })).toEqual(['10:20']);
    for (const a of horasDe('hora de chegada', { ...o, visita })) for (const b of horasDe('hora de saída', { ...o, visita, chegada: a })) expect(errados('[hora de chegada] [hora de saída]', (c) => (c.endsWith('chegada') ? a : b))).toEqual({});
  });
});
