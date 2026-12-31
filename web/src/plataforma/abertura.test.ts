import { describe, expect, it } from 'vitest';
import { chamado, chegou, dizConvite, dizEntrada, dizTeste, entradaDoConvite, parou, recadoDoConvite, zap, type ConviteFeito } from './abertura';

const v = { passo: 1, paciente: false, consulta: false, a_pagar: false, area: null, pediu: false };
describe('a abertura no painel', () => {
  it('diz onde cada um parou', () => {
    expect(chegou(v)).toBe('abriu');
    expect([v, { ...v, area: 'nutricao' as const }, { ...v, passo: 4 }, { ...v, passo: 5 }].map(parou)).toEqual(['Parou na profissão', 'Parou nos dados da clínica', 'Parou no e-mail e senha', 'Parou ao criar']);
    expect(parou({ ...v, passo: 6, a_pagar: true })).toBe('Parou no pagamento');
    expect([{ ...v, passo: 6 }, { ...v, passo: 6, paciente: true }, { ...v, passo: 6, paciente: true, consulta: true }, { ...v, pediu: true }].map(parou)).toEqual(['Falta o primeiro paciente', 'Falta a primeira consulta', 'Já atende', 'Pediu para entrar']);
  });
  it('dá por onde chamar quem parou, e só quando há contato', () => {
    const x = { ...v, clinica: null, para: null, pessoa: null, telefone: null, email: null };
    expect(chamado(x)).toBeNull();
    const criou = { ...x, passo: 6, a_pagar: true, clinica: 'Clínica Horta', pessoa: 'Lia Prado', email: 'lia@horta.exemplo' };
    expect(decodeURIComponent(chamado(criou)!.href)).toMatch(/^mailto:lia@horta.exemplo\?.*Oi, Lia\..*Clínica Horta.*falta só o pagamento/);
    expect(chamado({ ...criou, telefone: '11900000000' })!.href).toMatch(/^https:\/\/wa\.me\/5511900000000\?/);
    expect(chamado({ ...x, para: 'Horta' })!.href).toMatch(/^https:\/\/wa\.me\/\?text=/);
    expect(chamado({ ...criou, consulta: true })).toBeNull();
  });
  it('escreve o recado sem prometer teste que não há', () => {
    const c = { id: 'a', para: 'Horta', endereco: 'abrir.exemplo', segredo: 'x', vale_dias: 7, teste_dias: 14, nome: 'Lia Prado' };
    expect(recadoDoConvite(c, 'LINK')).toMatch(/^Lia, a sua clínica[\s\S]*LINK[\s\S]*já entra[\s\S]*14 dias grátis[\s\S]*vale 7 dias/);
    expect(recadoDoConvite({ ...c, teste_dias: null }, 'LINK')).not.toMatch(/teste|grátis|pagamento/);
    expect(recadoDoConvite({ ...c, teste_dias: 0 }, 'LINK')).toMatch(/faz o primeiro pagamento e entra[\s\S]*7 dias, devolvemos/);
    expect(zap('oi, tudo', '(11) 90000-0000')).toBe('https://wa.me/5511900000000?text=oi%2C%20tudo');
  });
  it('separa pagar antes, dias grátis e combinado à parte', () => {
    expect([0, 14, null].map(entradaDoConvite)).toEqual(['paga antes de entrar', '14 dias grátis', 'cobrança à parte']);
    expect(new Set([0, 14, null].map(dizEntrada)).size).toBe(3);
  });
  it('diz o estado do convite e do teste', () => {
    const c = { estado: 'vale', aberturas: 0, vale_ate: '2026-12-28T15:00:00Z', usos: 1, usos_ate: 3 } as ConviteFeito;
    expect(dizConvite(c)).toMatch(/^Ainda não abriu, vale até .*, 1 de 3 clínicas$/);
    expect(dizConvite({ ...c, estado: 'usado', usos_ate: 1 })).toBe('Virou clínica');
    const t = { situacao: 'implantacao', teste_aviso_em: null };
    expect([20, 5, 1, 0, -2].map((dias) => dizTeste({ ...t, dias }))).toEqual(['Faltam 20 dias', 'Faltam 5 dias, clínica sem aviso', 'Falta 1 dia, clínica sem aviso', 'Termina hoje, clínica sem aviso', 'Venceu há 2 dias, clínica sem aviso']);
  });
});
