import { describe, expect, it } from 'vitest';
import { antesDe, apoioDoDia, cabe, contra, filtraveis, dizAntes, dizPeriodo, gotas, grupos, mancheteDaOpiniao, mancheteDoDia, mostra, ordena, perfil, periodo, principal, recorta, semDesfecho, noPeriodo, vazias, vitrine } from './leitura';
import { fitas, porHora, semRepasse } from './margem';
import type { Forma, Rdo, Tabela } from './tipos';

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
    expect(contra('numero', 400, 100)).toBe('4 vezes o que foi');
    expect(contra('numero', 5, 0)).toBe('');
    expect(contra('porcento', 6000, 5500)).toBe('era 55%');
  });
  const t: Tabela = { colunas: [{ nome: 'Forma', tipo: 'texto' }, { nome: 'N', tipo: 'numero' }, { nome: 'Recebido', tipo: 'dinheiro' }], linhas: [['Pix', 3, 100], ['Dinheiro', null, 300]], total: ['Total', 3, 400], cortada: false };
  it('a margem reparte o preço e não chama de sobra o que ainda pode ser repasse', () => {
    const n = (nome: string, tipo: Forma = 'dinheiro') => ({ nome, tipo });
    const m: Tabela = {
      colunas: [n('Procedimento', 'texto'), n('Quantos', 'numero'), n('Preço'), n('Material'), n('Taxa'), n('Repasse'), n('Sobra'), n('Margem', 'porcento'), n('Sala, em minutos', 'minutos'), n('Sobra por hora')],
      linhas: [['Consulta', 2, 24000, 2500, 300, 9500, 11700, 4875, 40, 17550], ['Exame', 1, 9000, 'sem dado', 0, 'sem dado', 'sem dado', 'sem dado', 'sem dado', 'sem dado'], ['Curativo', 1, 1000, 1500, 0, 200, -700, -7000, 'sem dado', 'sem dado']],
      total: ['Total', 4, null, null, null, null, null, null, null, null],
      cortada: false,
    };
    const f = fitas(m, String);
    for (const x of f) expect(x.pedacos.reduce((s, q) => s + q.valor, 0)).toBe(x.tamanho);
    expect(f[1]!.pedacos.map((x) => [x.v, x.valor])).toEqual([['aberto', 9000]]);
    expect(f[1]!.diz).toBe('Preço 9000, material não lançado, taxa 0');
    expect(f[1]!.resto).toBe(9000);
    expect([f[2]!.sobra, f[2]!.tamanho]).toEqual([-700, 1700]);
    // "sem dado" fica no fim nos dois sentidos.
    expect([true, false].map((d) => ordena(m, 6, d).at(-1)![0])).toEqual(['Exame', 'Exame']);
    // O número do alto diz qual deixa mais, com o melhor dado que houver.
    expect(vitrine('margem', m)).toMatchObject({ tipo: 'dinheiro', valor: 17600, nome: 'por hora com Consulta' });
    expect(vitrine('margem', { ...m, linhas: [[...m.linhas[0]!.slice(0, 9), 'sem dado']] })).toMatchObject({ valor: 11700, nome: 'em cada Consulta' });
    expect(vitrine('margem', { ...m, linhas: [m.linhas[1]!] })).toMatchObject({ valor: 9000, nome: 'antes do repasse, com Exame' });
    expect(vazias(m)).toEqual([]);
    expect(vazias({ ...m, linhas: [m.linhas[1]!] })).toEqual([3, 5, 6, 7, 8, 9]);
    expect(porHora(m, String)).toBe('');
    // Sem repasse na clínica, a sobra é o que sobra do preço. A linha já fechada fica como veio.
    const livre = semRepasse({ ...m, linhas: [m.linhas[0]!, [...m.linhas[1]!.slice(0, 8), 30, 'sem dado']], id: 'margem', nome: '', de: '', ate: '', definicoes: ['Repasse: x'] } as never);
    expect(livre.linhas[0]).toEqual(m.linhas[0]);
    expect(livre.linhas[1]!.slice(5)).toEqual([0, 9000, 10000, 30, 18000]);
    expect(livre.definicoes[0]).toContain('zero');
    const outra = [...m.linhas[0]!];
    [outra[0], outra[9]] = ['Curativo', -1200];
    expect(porHora({ ...m, linhas: [outra, m.linhas[0]!] }, String)).toBe('Uma hora de sala com Consulta deixa 17600. Com Curativo, tira 1200.');
  });
  it('escolhe a coluna que vira água e ordena com vazio no fim', () => {
    expect(principal(t)).toBe(2);
    expect(principal({ ...t, total: null })).toBe(-1);
    expect(ordena(t, 2, true).map((l) => l[0])).toEqual(['Dinheiro', 'Pix']);
    expect(ordena(t, 1, true).map((l) => l[0])).toEqual(['Pix', 'Dinheiro']);
    expect(ordena(t, 1, false).map((l) => l[0])).toEqual(['Pix', 'Dinheiro']);
  });
});
describe('catálogo e filtro', () => {
  const t: Tabela = {
    colunas: [{ nome: 'Dia', tipo: 'dia' }, { nome: 'Quem', tipo: 'texto' }, { nome: 'Valor', tipo: 'dinheiro' }, { nome: 'Taxa', tipo: 'porcento' }],
    linhas: [['2026-12-01', 'Ângela', 100, 10], ['2026-12-01', 'Davi', 300, 30], ['2026-12-02', 'Ângela', 200, 20], ['2026-12-04', 'Davi', 50, 5], ['2026-12-04', 'Ângela', 0, 0], ['2026-12-04', 'Davi', 0, 0]],
    total: ['Total', null, 650, 20], cortada: false,
  };
  it('escolhe o número que apresenta, e conta linhas quando não há soma', () => {
    expect(vitrine('x', t)).toMatchObject({ tipo: 'dinheiro', valor: 650, nome: 'valor' });
    expect(vitrine('x', { ...t, total: null })).toMatchObject({ valor: 650 });
    expect(vitrine('novos', t)).toMatchObject({ valor: 6, nome: 'pacientes' });
  });
  it('desenha por dia, e nada quando não há o que desenhar', () => {
    expect(perfil(t, 2, { de: '2026-12-01', ate: '2026-12-04' })).toEqual([1, 0.5, 0, 0.125]);
    expect(perfil({ ...t, linhas: [] }, 2, { de: '2026-12-01', ate: '2026-12-04' })).toEqual([]);
  });
  it('põe data com hora em ordem de tempo', () => {
    const h: Tabela = { colunas: [{ nome: 'Quando', tipo: 'hora' }], linhas: [['02/12/2026 09:00'], ['30/11/2026 10:00'], ['02/12/2026 08:30']], total: null, cortada: false };
    expect(ordena(h, 0, false).map((l) => l[0])).toEqual(['30/11/2026 10:00', '02/12/2026 08:30', '02/12/2026 09:00']);
  });
  it('filtra sem inventar soma de porcentagem', () => {
    expect(filtraveis(t).map((x) => [x.nome, x.v.length])).toEqual([['Quem', 2]]);
    const r = recorta(t, 'angela', {});
    expect([r.linhas.length, r.total]).toEqual([3, ['Total', null, 300, null]]);
    expect(recorta(t, '', { 1: ['Davi'] }).linhas).toHaveLength(3);
    expect(recorta(t, '', { 1: [] })).toBe(t);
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
  it('quem está em consulta não aparece como quem ainda pode chegar', () => {
    const d = { ...r({ marcados: 6, atendidos: 1, faltas: 0 }, HOJE), aqui: { atendimento: 1, chegou: 2 } };
    expect(semDesfecho(d)?.sub).toBe('1 em atendimento, 2 já na clínica, 2 ainda podem chegar.');
    expect(semDesfecho(r({ marcados: 1, atendidos: 0, faltas: 0 }, HOJE))?.sub).toBe('Ainda pode chegar.');
    expect(semDesfecho(r({ marcados: 2, atendidos: 2, faltas: 0 }, HOJE))).toBeNull();
  });
});
describe('opinião', () => {
  it('com pouca gente não fala em cem', () => {
    expect(grupos([1, 0, 0, 0, 0, 0, 1, 2, 0, 3, 4])).toEqual([2, 2, 7]);
    expect(mancheteDaOpiniao([1, 0, 0, 0, 0, 0, 1, 2, 0, 3, 4])).toBe('7 de 11 recomendariam');
    expect(mancheteDaOpiniao([0, 0, 0, 0, 0, 0, 10, 20, 0, 0, 70])).toBe('De cada 100, 70 recomendariam e 10 saíram insatisfeitos');
    expect(mancheteDaOpiniao(Array(11).fill(0) as number[])).toBe('Ninguém respondeu ainda');
  });
  it('diz o período dentro de uma frase', () => {
    const h = '2026-12-22';
    expect((['hoje', 'semana', 'mes', 'passado', 'noventa'] as const).map((x) => noPeriodo(periodo(x, h), h))).toEqual(['hoje', 'nesta semana', 'neste mês', 'no mês passado', 'nos últimos 90 dias']);
    expect(noPeriodo({ de: '2026-10-01', ate: '2026-10-31' }, h)).toBe('em outubro');
  });
});
