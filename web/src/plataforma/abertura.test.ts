import { describe, expect, it } from 'vitest';
import { chegou, dizConvite, dizTeste, parou, recadoDoConvite, zap, type ConviteFeito } from './abertura';

const v = { passo: 1, paciente: false, consulta: false, area: null, pediu: false };
describe('a abertura no painel', () => {
  it('diz onde cada um parou', () => {
    expect(chegou(v)).toBe('abriu');
    expect([v, { ...v, area: 'nutricao' as const }, { ...v, passo: 4 }, { ...v, passo: 5 }].map(parou)).toEqual(['Parou na profissão', 'Parou no nome da clínica', 'Parou na senha', 'Parou ao abrir']);
    expect([{ ...v, passo: 6 }, { ...v, passo: 6, paciente: true }, { ...v, passo: 6, paciente: true, consulta: true }, { ...v, pediu: true }].map(parou)).toEqual(['Falta o primeiro paciente', 'Falta a primeira consulta', 'Já atende', 'Pediu para entrar']);
  });
  it('escreve o recado sem prometer teste que não há', () => {
    const c = { id: 'a', para: 'Horta', endereco: 'abrir.exemplo', segredo: 'x', vale_dias: 7, teste_dias: 14, nome: 'Lia Prado' };
    expect(recadoDoConvite(c, 'LINK')).toMatch(/^Lia, a sua clínica[\s\S]*LINK[\s\S]*14 dias de teste[\s\S]*vale 7 dias/);
    expect(recadoDoConvite({ ...c, teste_dias: null }, 'LINK')).not.toContain('teste');
    expect(zap('oi, tudo', '(11) 90000-0000')).toBe('https://wa.me/5511900000000?text=oi%2C%20tudo');
  });
  it('diz o estado do convite e do teste', () => {
    const c = { estado: 'vale', aberturas: 0, vale_ate: '2026-12-28T15:00:00Z', usos: 1, usos_ate: 3 } as ConviteFeito;
    expect(dizConvite(c)).toMatch(/^Ainda não abriu, vale até .*, 1 de 3 clínicas$/);
    expect(dizConvite({ ...c, estado: 'usado', usos_ate: 1 })).toBe('Virou clínica');
    const t = { situacao: 'implantacao', teste_aviso_em: null };
    expect([20, 5, 1, 0, -2].map((dias) => dizTeste({ ...t, dias }))).toEqual(['Faltam 20 dias', 'Faltam 5 dias, clínica sem aviso', 'Falta 1 dia, clínica sem aviso', 'Termina hoje, clínica sem aviso', 'Venceu há 2 dias, clínica sem aviso']);
  });
});
