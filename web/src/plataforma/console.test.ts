import { describe, expect, it } from 'vitest';
import { codigoDe, comCasa, duracaoDe, fala, filtroDe, ha, limiteDe, lugar, milhar, mudou, pode, porCento } from './console';

const T = Date.parse('2026-12-21T13:20:00Z');
describe('contas do console', () => {
  it('compara só quando há com o que comparar', () => {
    expect(mudou(0, 500)).toBeNull();
    expect(mudou(38, 269_000)).toBeNull();
    expect(mudou(100, 150)?.d).toBe(50);
    expect(mudou(200, 150)?.d).toBe(-25);
  });
  it('nunca arredonda uma falha para fora', () => {
    expect(porCento(0.99997)).not.toBe('100%');
    expect(porCento(1)).toBe('100%');
  });
  it('fala número e tempo curtos', () => {
    expect(milhar(3046)).toBe('3.046');
    expect(milhar(269_000)).toBe('269 mil');
    expect(ha('2026-12-21T13:19:40Z', T)).toBe('agora');
    expect(ha('2026-12-21T10:00:00Z', T)).toBe('há 3 h');
    expect(duracaoDe({ abriu_em: '2026-12-21T11:50:00Z', fechou_em: null }, T)).toBe('1 h 30');
    expect(limiteDe(1, 'pedidos')).toBe('1 pedido');
    expect(limiteDe(1, 'ms')).toBe('1 ms');
    expect(limiteDe(1, 'vezes')).toBe('1 vez');
    expect(limiteDe(5, '%')).toBe('5%');
  });
  it('faz do número do pedido um código para ler em voz alta', () => expect(codigoDe('3f9a21bc-0000-4000-8000-000000000000')).toBe('3F9A-21BC'));
  it('guarda o filtro no endereço e lê de volta', () => {
    const l = lugar('registros', { nivel: 'erro,lento', rota: 'GET /pacientes/{id}', clinica: null });
    expect(l.startsWith('#registros/')).toBe(true);
    expect(filtroDe(l.slice('#registros/'.length))).toEqual({ nivel: 'erro,lento', rota: 'GET /pacientes/{id}' });
    expect(filtroDe('0f33c529-0000-4000-8000-000000000000')).toEqual({});
  });
  it('põe a clínica no fim da frase sem dobrar o ponto', () => {
    expect(comCasa('anotou: Vão trocar o cartão.', 'Pequi')).toBe('anotou: Vão trocar o cartão, em Pequi');
    expect(fala({ acao: 'subiu_versao', quem: null, quando: '2026-12-21T13:20:00Z', detalhe: { versao: 'b7d21fe' }, clinica: null }, [])).toBe('Versão b7d21fe entrou no ar');
    expect(fala({ acao: 'viu_incidente', quem: 'Lia', quando: '2026-12-21T13:20:00Z', detalhe: { titulo: 'Disco enchendo' }, clinica: null }, [])).toBe('Lia viu o incidente Disco enchendo');
    // Quem abre a clínica e usa cupom é ela, não o servidor.
    const dela = { quem: null, quando: '2026-12-21T13:20:00Z', clinica: { nome: 'Clínica Horta' } };
    expect(fala({ ...dela, acao: 'abriu_clinica', detalhe: { de: 'site', area: 'nutricao' } }, [])).toMatch(/^A própria clínica se abriu sem convite.*, em Clínica Horta$/);
    expect(fala({ ...dela, acao: 'digitou_cupom', detalhe: { codigo: 'VERAO20', onde: 'abertura' } }, [])).toBe('A própria clínica usou o cupom VERAO20, ao abrir a clínica, em Clínica Horta');
  });
  it('cada papel muda só o que é dele', () => {
    expect(pode({ papel: 'dono' }, 'equipe')).toBe(true);
    expect(pode({ papel: 'operacao' }, 'cobranca')).toBe(false);
    expect(pode({ papel: 'financeiro' }, 'cobranca')).toBe(true);
    expect((['equipe', 'operacao', 'clientes', 'cobranca'] as const).some((a) => pode({ papel: 'leitura' }, a))).toBe(false);
  });
});
