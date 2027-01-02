import { describe, expect, it } from 'vitest';
import { momentos } from '../receita/frase';
import { convite, porDia, porTurno } from './marca';
import { comResposta, erroDaData, faltam, leData, leNumero, mascaraData, nomeInteiro, ondeParou, passosDe, por, quem, Traco, vazias } from './respostas';
import type { Pergunta } from './tipos';

describe('celular do paciente', () => {
  it('diz o que falta com a regra do servidor', () => {
    expect(faltam(vazias())).toEqual(['dados', 'motivo', 'alergia', 'remedios', 'autorizacao', 'chamar']);
    const r = vazias({ dados_certos: true, motivo: 'Retorno', alergia: 'sim', sem_remedio: true, autorizacao: { nome: 'Nair Coelho' }, chamar: 'Nair' });
    expect(faltam(r)).toEqual(['alergia']);
    expect(faltam({ ...r, alergias: [{ substancia: 'Látex' }] })).toEqual([]);
    expect(faltam({ ...r, alergia: 'nsei' })).toEqual([]);
  });
  const q = (id: string, x: Partial<Pergunta> = {}): Pergunta => ({ id, texto: id, tipo: 'texto', principal: false, ...x });
  const L = [q('notou', { principal: true }), q('come'), q('peso', { tipo: 'numero', de: 0.01, ate: 1500 })];
  const ids = (l: Pergunta[]): string[] => passosDe(l).map((p) => (typeof p === 'string' ? p : p.id));
  it('as da profissão entram depois do motivo, e a principal fica no lugar dele', () => {
    expect(ids([])).toEqual(['dados', 'motivo', 'alergia', 'remedios', 'autorizacao', 'chamar']);
    expect(ids(L)).toEqual(['dados', 'notou', 'come', 'peso', 'alergia', 'remedios', 'autorizacao', 'chamar']);
    expect(ids(L.slice(1))).toEqual(['dados', 'motivo', 'come', 'peso', 'alergia', 'remedios', 'autorizacao', 'chamar']);
  });
  it('quem conta o que notou não deve motivo, e pular as outras não trava', () => {
    const r = { ...vazias({ dados_certos: true, motivo: 'Prefere contar na consulta' }), ...comResposta(vazias(), L[0]!, 'Manca') };
    expect(r.motivo).toBeNull();
    expect(faltam(r, L)).toEqual(['alergia', 'remedios', 'autorizacao', 'chamar']);
    expect(comResposta(r, L[0]!, null)).toEqual({ perguntas: {} });
    expect(ondeParou(vazias(), L)).toBe(0);
    expect(ondeParou(r, L)).toBe(2);
    expect(ondeParou({ ...r, alergia: 'nao' }, L)).toBe(5);
    expect(ondeParou({ ...r, dados_certos: false }, L)).toBe(0);
  });
  it('lê o número como a pessoa digita', () => {
    expect([leNumero('5,2', L[2]!), leNumero('0', L[2]!), leNumero('dois', L[2]!), leNumero(' ', L[2]!), leNumero('1600', L[2]!)]).toEqual([5.2, null, null, null, null]);
  });
  it('diz de quem é sem tropeçar no artigo', () => {
    expect([por('Dra. Marina'), por('Dr. Davi'), por('Paula')]).toEqual(['pela Dra. Marina', 'pelo Dr. Davi', 'por Paula']);
  });
  it('lê a data como a pessoa digita', () => {
    expect(mascaraData('1403')).toBe('14/03');
    expect(mascaraData('14/03/1985')).toBe('14/03/1985');
    expect(leData('14/03/1985')).toBe('1985-03-14');
    for (const t of ['31/02/1985', '14/03/85', '01/01/2999', '']) expect(leData(t)).toBeNull();
  });
  it('assinatura: desenho que o servidor aceita', () => {
    const t = new Traco();
    t.comeca(10, 20);
    t.anda(10.2, 20.1);
    expect(t.vale).toBe(false);
    for (let i = 0; i < 20_000; i++) t.anda(10 + (i % 300), 20 + ((i * 7) % 90));
    expect(t.vale).toBe(true);
    expect(t.d.length).toBeLessThan(60_000);
    expect(t.d).toMatch(/^M[\dML .,-]+$/);
    expect(nomeInteiro('Nair')).toBe(false);
    expect(nomeInteiro(' Nair Coelho ')).toBe(true);
  });
  it('fala o nome de quem atende', () => {
    expect(quem('Dra. Marina Falcão')).toBe('a Dra. Marina Falcão');
    expect(quem('Paula Reis')).toBe('Paula Reis');
  });
});

describe('marcar pelo celular', () => {
  const v = (dia: string, h: string, quem = 'a') => ({ profissional_id: quem, inicio: `${dia}T${h}:00Z`, fim: `${dia}T${h}:00Z` });
  it('junta quem atende na mesma hora e separa por turno', () => {
    const { dias, continua } = porDia([v('2026-12-23', '11:00'), v('2026-12-23', '11:00', 'b'), v('2026-12-23', '18:00')], 'America/Sao_Paulo');
    expect(continua).toBeNull();
    expect(dias).toHaveLength(1);
    expect(dias[0]!.horas.map((h) => [h.min, h.quem])).toEqual([[480, ['a', 'b']], [900, ['a']]]);
    expect(porTurno(dias[0]!.horas).map(([n]) => n)).toEqual(['Manhã', 'Tarde']);
  });
  it('não mostra pela metade o dia que o servidor cortou', () => {
    const muitas = Array.from({ length: 60 }, (_, i) => v(i < 40 ? '2026-12-23' : '2026-12-24', `${12 + Math.floor((i % 40) / 10)}:${10 + (i % 10) * 5}`));
    const r = porDia(muitas, 'America/Sao_Paulo');
    expect(r.dias.map((d) => d.dia)).toEqual(['2026-12-23']);
    expect(r.continua).toBe('2026-12-24');
  });
  it('escreve um convite que o calendário aceita', () => {
    const t = convite({ id: 'x', inicio: '2026-12-23T13:30:00Z', min: 45, titulo: 'Retorno na Lumiar; sala 2', nota: 'Traga os exames pedidos na última consulta, e a lista dos remédios que toma.' }, 0);
    expect(t).toContain('DTSTART:20261223T133000Z\r\nDTEND:20261223T141500Z');
    expect(t).toContain('Lumiar\\; sala 2');
    expect(t.split('\r\n').every((l) => new TextEncoder().encode(l).length <= 75)).toBe(true);
  });
  it('põe o remédio na hora que a frase diz, e só nela', () => {
    const m = (instrucao: string, se_precisar = false) => momentos({ instrucao, se_precisar, vezes: null, jeito: 'texto' });
    expect(m('De manhã. Não pare por conta própria.')).toEqual([0]);
    expect(m('Junto do almoço.')).toEqual([1]);
    expect(m('1 comprimido de manhã e 1 à noite')).toEqual([0, 4]);
    expect(m('1 cápsula de 8 em 8 horas por 7 dias')).toEqual([5]);
    expect(m('Três vezes ao dia, a primeira de manhã')).toEqual([5]);
    expect(m('Uma vez por dia. Não tomar à noite.')).toEqual([5]);
    expect(m('Começar amanhã')).toEqual([5]);
    expect(m('Se tiver dor. No máximo três por dia.')).toEqual([6]);
  });
});
it('data torta diz por quê, e só depois de inteira', () => {
  expect(['31/0', '14/03/1985'].map(erroDaData)).toEqual(['', '']);
  expect(erroDaData('31/02/1985')).toContain('não existe');
  expect(erroDaData('01/01/2999')).toContain('ainda não chegou');
});
