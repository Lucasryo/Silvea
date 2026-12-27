import { describe, expect, it } from 'vitest';
import type { Guia, OrcamentoCurto } from '../dinheiro/tipos';
import { chamar, conversa, faixa, prazo, quandoCurto, respondeu, urgencia } from './regra';

const HOJE = '2026-12-21';
const orc = (m: Partial<OrcamentoCurto> = {}): OrcamentoCurto => ({
  id: 'o', paciente: { id: 'p', nome: 'Bruno Lacerda' }, profissional_id: null, titulo: 'Fisioterapia, 10 sessões', origem: 'balcao', situacao: 'enviado',
  total: 120000, desconto: 0, a_pagar: 120000, parcelas: 3, pacote_id: null, valido_ate: '2027-01-13', chamar_em: HOJE, motivo: null, chance: 80, chance_motivos: [],
  criado_em: '', enviado_em: '', visto_em: null, visto_vezes: 0, respondido_em: null, versao: 2, ...m,
});
const guia = (m: Partial<Guia> = {}): Guia => ({
  id: 'g', paciente: { id: 'p', nome: 'Rui Sampaio' }, convenio: { id: 'c', nome: 'Convênio Cedro' }, descricao: 'Ressonância', situacao: 'pedida', sessoes: null,
  usadas: 0, pedida_em: '2026-12-14', dias: 7, vence_em: null, recurso_ate: null, motivo: null, versao: 1, ...m,
});

describe('orçamentos', () => {
  it('no cartão, o dia de chamar cabe em poucas letras', () => {
    expect(quandoCurto({ chamar_em: '2026-12-16' }, '2026-12-22')).toEqual({ t: 'Era qua, 16/12', tarde: true });
    expect(['2026-12-22', '2026-12-23', '2026-12-29', null].map((d) => quandoCurto({ chamar_em: d }, '2026-12-22').t)).toEqual(['Hoje', 'Amanhã', 'Ter, 29/12', 'Sem dia para chamar']);
  });
  it('diz quando chamar, e quando passou', () => {
    expect(chamar({ chamar_em: '2026-12-18' }, HOJE)).toEqual({ t: 'Era para chamar sexta, 18/12', tarde: true });
    expect(chamar({ chamar_em: HOJE }, HOJE).t).toBe('Chamar hoje');
    expect(chamar({ chamar_em: '2026-12-22' }, HOJE).t).toBe('Chamar amanhã');
    expect(chamar({ chamar_em: '2027-01-04' }, HOJE).t).toBe('Chamar segunda, 04/01');
    expect(chamar({ chamar_em: null }, HOJE).tarde).toBe(false);
  });
  it('a chance tem palavra, não só cor', () => {
    expect([95, 60, 59, 40, 39, 5].map((c) => faixa(c).tom)).toEqual(['alta', 'alta', 'meia', 'meia', 'baixa', 'baixa']);
  });
  it('a mensagem nunca conta que vimos a pessoa abrir', () => {
    const t = conversa(orc({ visto_vezes: 3 }), 'Lumiar', HOJE);
    expect(t).toContain('Oi, Bruno! Aqui é da Lumiar.');
    expect(t).toContain('fisioterapia, 10 sessões');
    expect(t).toContain('R$ 1.200, em até 3 vezes');
    expect(t).not.toMatch(/abriu|viu|vimos/);
    expect(t).not.toContain('vale até');
  });
  it('avisa a validade só quando está perto, e muda o tom com quem recusou', () => {
    expect(conversa(orc({ valido_ate: '2026-12-26' }), 'Lumiar', HOJE)).toContain('Ele vale até 26/12.');
    expect(conversa(orc({ valido_ate: '2026-12-20' }), 'Lumiar', HOJE)).not.toContain('vale até');
    expect(conversa(orc({ situacao: 'recusado' }), 'Lumiar', HOJE)).not.toContain('R$');
    expect(conversa(orc({ titulo: 'RPG, 5 sessões' }), 'Lumiar', HOJE)).toContain('de RPG');
  });
});
describe('guias', () => {
  it('mostra o prazo que importa em cada situação', () => {
    expect(prazo(guia(), HOJE)).toEqual({ t: 'Sem resposta há 7 dias', tom: 'atencao' });
    expect(prazo(guia({ situacao: 'negada', recurso_ate: '2026-12-28' }), HOJE)).toEqual({ t: 'Recurso vence em 7 dias', tom: 'critico' });
    expect(prazo(guia({ situacao: 'negada', recurso_ate: '2026-12-20' }), HOJE).t).toBe('Prazo de recurso acabou em 20/12');
    expect(prazo(guia({ situacao: 'autorizada', vence_em: '2026-12-22' }), HOJE)).toEqual({ t: 'Vence amanhã', tom: 'atencao' });
    expect(prazo(guia({ situacao: 'autorizada', vence_em: '2027-02-01' }), HOJE).tom).toBe('');
  });
  it('põe na frente o que está para acabar', () => {
    const v = [guia({ id: 'nova', dias: 1 }), guia({ id: 'velha', dias: 30 }), guia({ id: 'recurso', situacao: 'negada', recurso_ate: HOJE })];
    expect(v.sort((a, b) => urgencia(b, HOJE) - urgencia(a, HOJE)).map((g) => g.id)).toEqual(['recurso', 'velha', 'nova']);
  });
});

describe('quando respondeu', () => {
  const o = { situacao: 'fechado' as const, respondido_em: '2026-12-21T18:00:00Z' };
  it('hoje e ontem saem por extenso, e o resto com o dia', () => {
    expect(respondeu(o, 'America/Sao_Paulo', '2026-12-21')).toBe('Fechou hoje');
    expect(respondeu(o, 'America/Sao_Paulo', '2026-12-22')).toBe('Fechou ontem');
    expect(respondeu(o, 'America/Sao_Paulo', '2026-12-28')).toBe('Fechou segunda, 21/12');
    expect(respondeu({ ...o, respondido_em: null }, 'America/Sao_Paulo', '2026-12-21')).toBe('');
  });
});
