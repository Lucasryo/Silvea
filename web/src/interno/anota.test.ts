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
  it('lê daqui a pouco', () => {
    expect(le('ver a sala em 20 minutos')).toEqual(['Ver a sala', HOJE, 640]);
    expect(le('ligar daqui a 2 horas')).toEqual(['Ligar', HOJE, 740]);
  });
  it('número que não é hora continua no texto', () => {
    expect(le('Separar 2 kits para a sala 3')).toEqual(['Separar 2 kits para a sala 3', null, null]);
    expect(le('Comprar 40 luvas')).toEqual(['Comprar 40 luvas', null, null]);
  });
});
