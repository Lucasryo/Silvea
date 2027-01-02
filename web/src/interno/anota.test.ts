import { describe, expect, it } from 'vitest';
import { partes } from '../nucleo/tempo';
import { anotado } from './anota';

const F = 'America/Sao_Paulo';
const HOJE = '2026-12-21'; // segunda
const le = (t: string): [string, string | null, number | null] => {
  const a = anotado(t, HOJE, 620, F);
  const p = a.prazo ? partes(a.prazo, F) : null;
  return [a.texto, p?.dia ?? null, p?.min ?? null];
};
describe('anotar depressa', () => {
  it('sem prazo, o texto fica como veio', () => expect(le('Pedir água para a copa')).toEqual(['Pedir água para a copa', null, null]));
  it('lê a hora de hoje', () => {
    expect(le('ligar para Nair às 15h')).toEqual(['Ligar para Nair', HOJE, 900]);
    expect(le('Ligar para Nair 15:30')).toEqual(['Ligar para Nair', HOJE, 930]);
    expect(le('avisar o Dr. Davi às 16h45')).toEqual(['Avisar o Dr. Davi', HOJE, 1005]);
  });
  it('hora que passou é de amanhã', () => expect(le('ligar às 9h')).toEqual(['Ligar', '2026-12-22', 540]));
  it('lê dia falado', () => {
    expect(le('conferir luvas amanhã')).toEqual(['Conferir luvas', '2026-12-22', 1080]);
    expect(le('ligar depois de amanhã às 8h')).toEqual(['Ligar', '2026-12-23', 480]);
    expect(le('fechar escala na sexta')).toEqual(['Fechar escala', '2026-12-25', 1080]);
    expect(le('fechar escala até segunda-feira')).toEqual(['Fechar escala', '2026-12-28', 1080]);
  });
  it('pedido de horário: o dia é da consulta, e a hora fica no texto para quem marca', () => {
    for (const t of ['Marcar a Nair sexta às 10', 'marcar Nair amanhã às 15h', 'Remarcar o Bruno para amanhã às 9h', 'pedir para a recepção marcar a Nair na sexta às 10h', 'Agendar retorno da Nair às 16h']) expect(le(t), t).toEqual([t, null, null]);
    expect(le('marcar a Nair até sexta')).toEqual(['Marcar a Nair', '2026-12-25', 1080]);
    expect(le('ligar para marcar o exame às 15h')).toEqual(['Ligar para marcar o exame', HOJE, 900]);
  });
  it('lê daqui a pouco', () => {
    expect(le('ver a sala em 20 minutos')).toEqual(['Ver a sala', HOJE, 640]);
    expect(le('ligar daqui a 2 horas')).toEqual(['Ligar', HOJE, 740]);
    expect(le('ligar daqui a meia hora')).toEqual(['Ligar', HOJE, 650]);
  });
  it('lê a tarde, a meia hora e o dia contado a partir de hoje', () => {
    expect(le('ligar às 3 da tarde')).toEqual(['Ligar', HOJE, 900]);
    expect(le('ligar amanhã às 8 e meia')).toEqual(['Ligar', '2026-12-22', 510]);
    expect(le('ligar às 7 da noite')).toEqual(['Ligar', HOJE, 1140]);
    expect(le('conferir em 9 dias às 11h')).toEqual(['Conferir', '2026-12-30', 660]);
    expect(le('conferir daqui a 2 semanas ao meio-dia')).toEqual(['Conferir', '2027-01-04', 720]);
    expect(le('trocar o filtro daqui a 1 mês às 15h')).toEqual(['Trocar o filtro', '2027-01-20', 900]);
  });
  it('"às 3" é da tarde, e volta para conferir; "às 03:00" é de madrugada', () => {
    expect(anotado('ligar amanhã às 3', HOJE, 620, F)).toMatchObject({ prazo: '2026-12-22T18:00:00Z', falta: 'Entendi 15:00.' });
    expect(le('ligar amanhã às 03:00')).toEqual(['Ligar', '2026-12-22', 180]);
  });
  it('número que não é hora continua no texto', () => {
    expect(le('Separar 2 kits para a sala 3')).toEqual(['Separar 2 kits para a sala 3', null, null]);
    expect(le('Comprar 40 luvas')).toEqual(['Comprar 40 luvas', null, null]);
  });
});
