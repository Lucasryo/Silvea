import { describe, expect, it } from 'vitest';
import { falta, pedeFim, porQuem, semConta, type Aberta, type Fim } from './fim';

const aberta = (id: string, prof: string): Aberta => ({ id, compromisso_id: null, paciente: `P${id}`, profissional: prof, profissional_id: prof, usuario_id: `u-${prof}`, comecou_em: '2026-12-21T12:00:00Z', dia: null });
const nada: Fim = { soltos: [], abertas: [], sem_cobranca: [] };

describe('o que falta para fechar o dia', () => {
  it('onze consultas sem horário, abertas, não deixam dizer que está tudo certo', () => {
    const abertas = Array.from({ length: 11 }, (_, i) => aberta(String(i), 'marina'));
    expect(falta({ ...nada, abertas })).toBe('11 consultas abertas');
    expect(falta(nada)).toBe('');
    expect(falta({ soltos: [{ id: 'x', paciente: 'N', profissional: 'M', situacao: 'marcado', inicio: '' }], abertas: [aberta('1', 'm')], sem_cobranca: null })).toBe('1 horário sem desfecho e 1 consulta aberta');
  });
  it('a mesma pessoa não aparece em quem saiu sem pagar e em sem cobrança', () => {
    const s = (c: string | null, p: string) => ({ compromisso_id: c, paciente_id: p, paciente: p, tipo: 'Consulta', quando: '' });
    const f = { ...nada, sem_cobranca: [s('c1', 'nair'), s(null, 'rosa'), s(null, 'beto')] };
    expect(semConta(f, [{ id: 'c1', conta: { paciente: { id: 'nair' } } }, { id: 'c9', conta: { paciente: { id: 'beto' } } }]).map((x) => x.paciente_id)).toEqual(['rosa']);
    expect(semConta({ ...nada, sem_cobranca: null }, [])).toEqual([]);
  });
  it('as minhas eu continuo, e as dos outros viram um pedido para cada um', () => {
    const { minhas, outros } = porQuem([aberta('1', 'marina'), aberta('2', 'davi'), aberta('3', 'davi')], 'marina');
    expect(minhas.map((x) => x.id)).toEqual(['1']);
    expect(outros.map((x) => [x.nome, x.usuario, x.v.length])).toEqual([['davi', 'u-davi', 2]]);
  });
  it('o Assistente conhece fechar o dia, e não confunde com bloquear a agenda', () => {
    for (const t of ['fechar o dia', 'Fecha o dia', 'posso fechar o caixa hoje?', 'falta alguma coisa pra fechar o dia?', 'quero encerrar o dia']) expect(pedeFim(t), t).toBe(true);
    for (const t of ['fechar o dia 12', 'fecha a agenda de amanhã', 'fechar o dia 24/12 da clínica', 'encerrar a consulta', 'como foi o dia']) expect(pedeFim(t), t).toBe(false);
  });
});
