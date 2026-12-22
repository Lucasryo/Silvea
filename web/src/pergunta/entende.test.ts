import { describe, expect, it } from 'vitest';
import { pareceP } from '../menu/frase';
import { entende } from './entende';

// Uma terça.
const HOJE = '2026-12-22';
const e = (t: string) => { const p = entende(t, HOJE); return p && [p.tema, p.quando.de, p.quando.ate, p.quem]; };

describe('pergunta em português', () => {
  it('dinheiro olha para trás', () => {
    expect(e('Quanto entrou hoje?')).toEqual(['entrou', HOJE, HOJE, '']);
    expect(e('quanto faturamos no mês passado')).toEqual(['entrou', '2026-11-01', '2026-11-30', '']);
    expect(e('quanto gastamos em outubro')).toEqual(['saiu', '2026-10-01', '2026-10-31', '']);
    expect(e('quanto entrou na segunda')).toEqual(['entrou', '2026-12-21', '2026-12-21', '']);
    expect(e('quanto entrou na terça')).toEqual(['entrou', '2026-12-15', '2026-12-15', '']);
    expect(e('quem está devendo')?.[0]).toBe('deve');
  });
  it('agenda olha para a frente', () => {
    expect(e('quem falta confirmar amanhã?')).toEqual(['confirmar', '2026-12-23', '2026-12-23', '']);
    expect(e('Próximo horário livre da Dra. Marina')).toEqual(['livre', HOJE, HOJE, 'marina']);
    expect(e('tem vaga na sexta com o Davi')).toEqual(['livre', '2026-12-25', '2026-12-25', 'davi']);
    expect(e('quantos pacientes tem amanhã')).toEqual(['quem_vem', '2026-12-23', '2026-12-23', '']);
    expect(e('quantos horários marcados em janeiro')?.slice(0, 3)).toEqual(['quem_vem', '2027-01-01', '2027-01-31']);
  });
  it('vaga dita do jeito que se fala, com a parte do dia', () => {
    const v = (t: string) => { const p = entende(t, HOJE)!; return [p.tema, p.quando.de, p.quem, p.turno?.diz ?? '', p.aberto]; };
    expect(v('tem horário com a Dra. Marina quinta de tarde?')).toEqual(['livre', '2026-12-24', 'marina', 'à tarde', false]);
    expect(v('tem vaga amanhã de manhã?')).toEqual(['livre', '2026-12-23', '', 'de manhã', false]);
    expect(v('tem vaga amanhã?')).toEqual(['livre', '2026-12-23', '', '', false]);
    expect(v('quando o Dr. Davi pode?')).toEqual(['livre', HOJE, 'davi', '', true]);
    expect(v('tem hora na sexta depois das 15h?')).toEqual(['livre', '2026-12-25', '', 'depois das 15h', false]);
    expect(v('dá para marcar hoje antes das 10:30')).toEqual(['livre', HOJE, '', 'antes das 10:30', false]);
    expect(entende('tem horário marcado amanhã?', HOJE)?.tema).toBe('quem_vem');
  });
  it('faltas, espera e estoque', () => {
    expect(e('quem faltou na semana passada')).toEqual(['faltou', '2026-12-14', '2026-12-20', '']);
    expect(e('quantos atendemos ontem')).toEqual(['atendidos', '2026-12-21', '2026-12-21', '']);
    expect(e('quem está esperando')?.[0]).toBe('esperando');
    expect(e('o que está acabando no estoque')?.[0]).toBe('acabando');
  });
  it('se o sistema valeu é conta do mês', () => {
    expect(e('A Silvea se pagou?')).toEqual(['valeu', '2026-12-01', '2026-12-31', '']);
    expect(e('valeu a pena em novembro')?.slice(0, 3)).toEqual(['valeu', '2026-11-01', '2026-11-30']);
  });
  it('o que não é pergunta conhecida fica de fora', () => {
    expect(entende('qual o sentido da vida', HOJE)).toBeNull();
    expect(pareceP('Nair Coelho')).toBe(false);
    expect(pareceP('quem faltou')).toBe(true);
    expect(e('quanto entrou em 31/02')?.slice(1, 3)).toEqual([HOJE, HOJE]);
  });
});
