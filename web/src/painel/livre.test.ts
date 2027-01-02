import { describe, expect, it } from 'vitest';
import type { FichaBase } from '../cadastro/campos';
import type { Compromisso, Situacao } from '../nucleo/tipos';
import type { Atende } from '../primeiro/passos';
import { FEITO, VAZIA } from '../primeiro/passos';
import type { Tipo } from '../salas/catalogo';
import { dizLivre, oQueFalta, proximoDe } from './livre';

const FUSO = 'America/Sao_Paulo', HOJE = '2026-12-28';
const c = (id: string, inicio: string, situacao: Situacao = 'marcado', profissional_id = 'eu'): Compromisso => ({ id, inicio, situacao, profissional_id, paciente: { id: `p${id}`, nome: 'Ana Prado' } }) as Compromisso;

describe('o dia vazio de quem atende', () => {
  it('acha o próximo horário de pé, o mais cedo depois de hoje', () => {
    const l = [c('3', '2026-12-30T11:00:00Z'), c('2', '2026-12-29T14:00:00Z'), c('1', '2026-12-29T11:00:00Z', 'confirmado')];
    expect(proximoDe(l, HOJE, 'eu', FUSO)?.id).toBe('1');
  });
  it('não oferece o de hoje, o desmarcado nem o do colega', () => {
    const l = [c('hoje', '2026-12-28T20:00:00Z'), c('saiu', '2026-12-29T11:00:00Z', 'cancelado'), c('dela', '2026-12-29T11:00:00Z', 'marcado', 'colega')];
    expect(proximoDe(l, HOJE, 'eu', FUSO)).toBeNull();
  });
  it('o fim da noite ainda é hoje, mesmo com a data de amanhã em Londres', () => {
    expect(proximoDe([c('noite', '2026-12-29T01:30:00Z')], HOJE, 'eu', FUSO)).toBeNull();
  });
  it('diz como está hoje e quando começa o próximo', () => {
    expect(dizLivre({ atendidos: 0, proximo: c('1', '2026-12-29T11:00:00Z'), hoje: HOJE, fuso: FUSO })).toEqual({ titulo: 'Hoje está livre', texto: 'Amanhã começa às 08:00.' });
    expect(dizLivre({ atendidos: 3, proximo: null, hoje: HOJE, fuso: FUSO })).toEqual({ titulo: 'Você atendeu todo mundo de hoje', texto: 'Ninguém marcado nos próximos dias.' });
    expect(dizLivre({ atendidos: 3, abertas: 11, proximo: null, hoje: HOJE, fuso: FUSO }).titulo, 'consulta aberta sem horário não é dia terminado').toBe('Falta encerrar 11 consultas');
  });
});

describe('o que falta para atender', () => {
  const dados = { faltam: { documento: [] } } as unknown as FichaBase;
  const atendem = [{ ativo: true }] as Atende[];
  const tipos = [{ ativo: true, preco: 25_000 }] as Tipo[];
  it('pede um passo por vez, o que segura mais primeiro', () => {
    expect(oQueFalta(VAZIA)?.v).toBe('equipe');
    expect(oQueFalta({ ...VAZIA, atendem })?.v).toBe('precos');
    expect(oQueFalta({ ...VAZIA, atendem, tipos })?.v).toBe('dados');
  });
  it('quem atende sem mais ninguém na equipe não ouve que falta dizer quem atende', () => {
    const eu = [{ ativo: true, usuario: { id: 'd', nome: 'Marina' } }] as Atende[];
    expect(FEITO.equipe({ ...VAZIA, atendem: eu })).toBe(false);
    expect(oQueFalta({ ...VAZIA, atendem: eu })?.v).toBe('precos');
    expect(oQueFalta({ ...VAZIA, atendem: [{ ...eu[0]!, ativo: false }] })?.v).toBe('equipe');
  });
  it('completa, não cobra sala, planilha nem o primeiro horário', () => {
    expect(oQueFalta({ ...VAZIA, atendem, tipos, dados })).toBeNull();
  });
  it('o que o cartão dos primeiros dias já cobra não se cobra de novo embaixo', () => {
    expect(oQueFalta({ ...VAZIA, atendem, tipos }, 'dados')).toBeNull();
    expect(oQueFalta({ ...VAZIA, atendem }, 'dados')?.v).toBe('precos');
  });
});
