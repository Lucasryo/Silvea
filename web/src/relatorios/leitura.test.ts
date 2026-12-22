import { describe, expect, it } from 'vitest';
import { antesDe, apoioDoDia, cabe, contra, dizAntes, dizPeriodo, gotas, grupos, mancheteDaOpiniao, mancheteDoDia, mostra, ordena, periodo, principal } from './leitura';
import type { Rdo, Tabela } from './tipos';

const HOJE = '2026-12-21';
const sem = (t: string): string => t.replace(/\u00a0/g, ' ');
describe('períodos', () => {
  it('diz o que a pessoa diria', () => {
    expect(dizPeriodo(periodo('mes', HOJE), HOJE)).toBe('este mês');
    expect(dizPeriodo(periodo('passado', HOJE), HOJE)).toBe('mês passado');
    expect(dizPeriodo({ de: '2026-10-01', ate: '2026-10-31' }, HOJE)).toBe('outubro');
    expect(dizPeriodo({ de: '2025-02-01', ate: '2025-02-28' }, HOJE)).toBe('fevereiro de 2025');
    expect(dizPeriodo({ de: '2026-12-03', ate: '2026-12-09' }, HOJE)).toBe('de 03/12 a 09/12');
    expect(dizPeriodo({ de: '2026-12-03', ate: '2026-12-03' }, HOJE)).toBe('dia 03/12');
  });
  it('compara pedaços iguais', () => {
    expect(antesDe({ de: '2026-12-01', ate: '2026-12-21' })).toEqual({ de: '2026-11-01', ate: '2026-11-21' });
    expect(antesDe({ de: '2026-03-01', ate: '2026-03-30' })).toEqual({ de: '2026-02-01', ate: '2026-02-28' });
    expect(antesDe({ de: '2026-02-01', ate: '2026-02-28' })).toEqual({ de: '2026-01-01', ate: '2026-01-31' });
    expect(antesDe({ de: '2026-12-14', ate: '2026-12-20' })).toEqual({ de: '2026-12-07', ate: '2026-12-13' });
    expect(dizAntes({ de: '2026-11-01', ate: '2026-11-21' })).toBe('até 21 de novembro');
    expect(cabe({ de: '2026-12-02', ate: '2026-12-01' })).toBe(false);
    expect(cabe({ de: '2025-01-01', ate: '2026-12-01' })).toBe(false);
  });
});
describe('valores', () => {
  it('cada tipo do seu jeito, e vazio não é zero', () => {
    expect(mostra('porcento', 1429)).toBe('14,3%');
    expect(mostra('minutos', 315)).toBe('5 h 15');
    expect(mostra('dia', '2026-12-21')).toBe('21/12/2026');
    expect(sem(mostra('dinheiro', 650999))).toBe('R$ 6.509,99');
    expect(mostra('numero', null)).toBe('');
    expect(mostra('numero', 0)).toBe('0');
  });
  it('compara sem inventar', () => {
    expect(contra('dinheiro', 112, 100)).toBe('12% a mais que');
    expect(contra('numero', 97, 100)).toBe('3% a menos que');
    expect(contra('numero', 5, 0)).toBe('');
    expect(contra('porcento', 6000, 5500)).toBe('era 55%');
  });
  const t: Tabela = { colunas: [{ nome: 'Forma', tipo: 'texto' }, { nome: 'N', tipo: 'numero' }, { nome: 'Recebido', tipo: 'dinheiro' }], linhas: [['Pix', 3, 100], ['Dinheiro', null, 300]], total: ['Total', 3, 400], cortada: false };
  it('escolhe a coluna que vira água e ordena com vazio no fim', () => {
    expect(principal(t)).toBe(2);
    expect(principal({ ...t, total: null })).toBe(-1);
    expect(ordena(t, 2, true).map((l) => l[0])).toEqual(['Dinheiro', 'Pix']);
    expect(ordena(t, 1, true).map((l) => l[0])).toEqual(['Pix', 'Dinheiro']);
    expect(ordena(t, 1, false).map((l) => l[0])).toEqual(['Pix', 'Dinheiro']);
  });
});
describe('o dia', () => {
  const r = (n: Record<string, number>, dia = '2026-12-18'): Rdo => ({ dia, hoje: HOJE, fechado_em: null, tabelas: {}, mudou: [], por_quem: [], anotacoes: [], numeros: Object.entries(n).map(([chave, v]) => ({ chave, grupo: '', nome: '', diz: '', tipo: 'numero', dia: v, acumulado: v })) });
  it('fala do que aconteceu', () => {
    const d = r({ marcados: 22, atendidos: 20, faltas: 1, cancelados: 4, recebido: 65000, saiu: 0 });
    expect(gotas(d)).toEqual({ atendido: 20, faltou: 1, espera: 1, cancelado: 4 });
    expect(mancheteDoDia(d)).toBe('20 de 22 atendidos');
    expect(sem(apoioDoDia(d))).toBe('Entrou R$ 650.');
    expect(mancheteDoDia(r({ marcados: 3, atendidos: 3, faltas: 0 }))).toBe('As 3 pessoas marcadas vieram');
    expect(mancheteDoDia(r({ marcados: 8, atendidos: 2, faltas: 0 }, HOJE))).toBe('2 de 8 já atendidos');
    expect(sem(mancheteDoDia(r({ recebido: 65000 })))).toBe('Entrou R$ 650');
  });
});
describe('opinião', () => {
  it('com pouca gente não fala em cem', () => {
    expect(grupos([1, 0, 0, 0, 0, 0, 1, 2, 0, 3, 4])).toEqual([2, 2, 7]);
    expect(mancheteDaOpiniao([1, 0, 0, 0, 0, 0, 1, 2, 0, 3, 4])).toBe('7 de 11 recomendariam');
    expect(mancheteDaOpiniao([0, 0, 0, 0, 0, 0, 10, 20, 0, 0, 70])).toBe('De cada 100, 70 recomendariam e 10 saíram insatisfeitos');
    expect(mancheteDaOpiniao(Array(11).fill(0) as number[])).toBe('Ninguém respondeu ainda');
  });
});
