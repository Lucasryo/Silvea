import { describe, expect, it } from 'vitest';
import type { Atende, Direcao } from '../dinheiro/tipos';
import { caiu, contra, decisoes, eSe, faltas, insatisfeitos, manchete, media, melhor, porque } from './leitura';

const reais = (v: number): string => `R$ ${v / 100}`;
const h = (ocupacao: number, m = 0): { abertas_min: number; ocupadas_min: number; ocupacao: number; horarios: number; faltas: number } => ({ abertas_min: 1000, ocupadas_min: ocupacao / 10, ocupacao, horarios: 50, faltas: m });
const quem = (curto: string, agora: number, antes: number): Atende => ({ id: curto, nome: curto, curto, ...h(agora), antes: h(antes) });
const base = (m: Partial<Direcao> = {}): Direcao => ({
  mes: '2026-12', ate: '2026-12-20', antes_ate: '2026-11-20', acabou: false, dias_abertos: { valor: 16, antes: 14 },
  entrou: { valor: 8500000, antes: 7500000, variacao: 50, partes: [] }, saiu: { valor: 5200000, antes: 4800000, variacao: 0, partes: [] }, taxas: { valor: 3600, antes: 0 }, sobra: { valor: 3296400, antes: 2700000 },
  hoje: { entrou: 0, saiu: 0 }, vai_entrar: { valor: 2600000, atrasado: 0 }, vai_sair: { valor: 1400000, atrasado: 0 }, previsao: 4496400, meta: { mes: '2026-12', valor: 5000000, versao: 1, falta: 503600 },
  dias: [], agenda: { ...h(7600, 3), antes: h(8000, 4), profissionais: [quem('Dra. Marina', 8800, 8800), quem('Dr. Davi', 6000, 7600)] },
  orcamentos_parados: { n: 0, valor: 0, maiores: [] }, autorizacoes: { esperando: 0, vencendo: 0, negadas: 0, mais_antigas: [] }, ...m,
});

describe('frase da direção', () => {
  it('diz o ritmo por dia aberto e onde não vai bem', () => {
    expect(manchete(base(), reais)).toBe('Dezembro está no ritmo de novembro, menos a agenda do Dr. Davi');
    expect(manchete(base({ entrou: { valor: 1, antes: 1, variacao: -900, partes: [] } }), reais)).toBe('Dezembro está atrás de novembro');
    expect(manchete(base({ acabou: true, entrou: { valor: 1, antes: 1, variacao: 900, partes: [] }, agenda: { ...h(1), antes: h(1), profissionais: [] } }), reais)).toBe('Dezembro foi melhor que novembro');
    expect(manchete(base({ acabou: true, entrou: { valor: 1, antes: 0, variacao: null, partes: [] } }), reais)).toBe('Dezembro deixou R$ 32964');
    expect(manchete(base({ ate: null }), reais)).toMatch(/começa a contar amanhã/);
  });
  it('conta os dias abertos a mais antes de dizer que cresceu', () => {
    expect(porque(base(), reais)).toBe('R$ 10000 a mais que em novembro até o mesmo dia. Dezembro teve dois dias abertos a mais: por dia, está igual.');
    expect(porque(base({ dias_abertos: { valor: 15, antes: 15 } }), reais)).toMatch(/Os dois com 15 dias abertos\.$/);
    expect(porque(base({ entrou: { valor: 100, antes: 0, variacao: null, partes: [] } }), reais)).toMatch(/Não há novembro para comparar/);
  });
});
describe('o que pede a pessoa', () => {
  it('guia antiga primeiro, meta por último, e nada inventado', () => {
    const d = base({ autorizacoes: { esperando: 2, vencendo: 0, negadas: 1, mais_antigas: [{ id: 'g', paciente: 'Ângela Moura', convenio: 'Convênio Cedro', descricao: 'Ultrassom do punho', dias: 9 }, { id: 'n', paciente: 'Teresa Nunes', convenio: 'Convênio Cedro', descricao: 'x', dias: 3 }] } });
    expect(decisoes(d, { meta: true }, reais).map((x) => x.id)).toEqual(['g', 'negadas', 'agenda-Dr. Davi', 'meta']);
    expect(decisoes(d, { meta: true }, reais)[0]!.titulo).toBe('Ângela espera o convênio há 9 dias');
  });
  it('sem meta, só pede a quem pode definir', () => {
    const d = base({ meta: null, agenda: { ...h(1), antes: h(1), profissionais: [] } });
    expect(decisoes(d, { meta: true }, reais).map((x) => x.id)).toEqual(['sem-meta']);
    expect(decisoes(d, { meta: false }, reais)).toEqual([]);
  });
});
describe('quem saiu insatisfeito', () => {
  const um = { paciente: 'Joana Tavares', nota: 4, texto: 'Esperei demais.' };
  it('vem com o nome, a nota e o que a pessoa escreveu', () => {
    expect(insatisfeitos([])).toEqual([]);
    expect(insatisfeitos([um])[0]).toMatchObject({ titulo: 'Joana deu nota 4', texto: '\u201cEsperei demais.\u201d' });
    expect(insatisfeitos([{ ...um, texto: null }, um])[0]).toMatchObject({ titulo: '2 pessoas deram nota baixa', texto: 'Joana deu 4. Não escreveu o motivo.' });
  });
});
describe('contas de desenho', () => {
  it('queda só conta com horas abertas nos dois meses', () => {
    expect(caiu(quem('a', 6000, 7600))).toBe(true);
    expect(caiu(quem('a', 7000, 7600))).toBe(false);
    expect(caiu({ ...quem('a', 0, 7600), abertas_min: 0 })).toBe(false);
    expect(caiu({ ...quem('a', 0, 7600), antes: { ...h(7600), horarios: 0 } })).toBe(false);
  });
  it('comparar com zero não vira crescimento', () => {
    expect([contra({ valor: 5, antes: 0 }, reais), contra({ valor: 500, antes: 500 }, reais), contra({ valor: 200, antes: 500 }, reais)]).toEqual(['', 'igual', 'R$ 3 a menos']);
  });
  it('faltas, média e melhor dia não quebram com nada', () => {
    expect(faltas({ horarios: 0, faltas: 0 })).toBe(0);
    expect(faltas({ horarios: 236, faltas: 14 })).toBe(593);
    expect([media([]), melhor([])]).toEqual([0, null]);
    expect(media([{ entrou: 100 }, { entrou: 201 }])).toBe(151);
  });
  it('e se: tudo como previsto dá a previsão', () => {
    const d = base({ orcamentos_parados: { n: 1, valor: 1000000, maiores: [] } });
    expect(eSe(d, 100, 0)).toBe(d.previsao);
    expect(eSe(d, 50, 50)).toBe(d.previsao - 1300000 + 500000);
  });
});
