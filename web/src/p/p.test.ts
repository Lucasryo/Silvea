import { describe, expect, it } from 'vitest';
import { faltam, leData, mascaraData, nomeInteiro, quem, Traco, vazias } from './respostas';

describe('celular do paciente', () => {
  it('diz o que falta com a regra do servidor', () => {
    expect(faltam(vazias())).toEqual(['dados', 'motivo', 'alergia', 'remedios', 'autorizacao', 'chamar']);
    const r = vazias({ dados_certos: true, motivo: 'Retorno', alergia: 'sim', sem_remedio: true, autorizacao: { nome: 'Nair Coelho' }, chamar: 'Nair' });
    expect(faltam(r)).toEqual(['alergia']);
    expect(faltam({ ...r, alergias: [{ substancia: 'Látex' }] })).toEqual([]);
    expect(faltam({ ...r, alergia: 'nsei' })).toEqual([]);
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
