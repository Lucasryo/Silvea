import { describe, expect, it } from 'vitest';
import { DA_ABA, daLinha, dasInfusoes, desdeAUltima, dosExames, dosMovimentos, dosOrcamentos, junta, porDia, proximoHorario, type Evento, type TipoEvento } from './historia';

const dia = (q: string): string => q.slice(0, 10);
const e = (tipo: TipoEvento, d: string, o: Partial<Evento> = {}): Evento => ({ chave: `${tipo}:${o.id ?? d}`, tipo, id: d, dia: d, quando: `${d}T12:00:00Z`, titulo: tipo, texto: '', quem: null, prof: null, ...o });

describe('a linha do tempo única', () => {
  it('o próximo horário é o mais cedo que ainda vai acontecer, nunca a consulta já encerrada', () => {
    const agora = Date.parse('2026-12-21T13:00:00Z');
    const m = (id: string, quando: string, situacao: string) => ({ tipo: 'horario' as const, id, quando, titulo: 'Consulta', texto: null, situacao, valor: null, por: null });
    const l = dosMovimentos([m('longe', '2027-01-20T13:00:00Z', 'marcado'), m('perto', '2026-12-28T13:00:00Z', 'confirmado'), m('feita', '2026-12-21T17:00:00Z', 'finalizado'), m('saiu', '2026-12-22T17:00:00Z', 'cancelado'), m('antes', '2026-12-01T17:00:00Z', 'marcado')], dia);
    expect(proximoHorario(l, agora)?.id).toBe('perto');
    expect(proximoHorario(l.filter((x) => x.id === 'feita'), agora)).toBeUndefined();
  });
  it('põe tudo em ordem, sem repetir', () => {
    const l = junta([{ eventos: [e('consulta', '2026-11-20'), e('consulta', '2026-09-18')], mais: false }, { eventos: [e('receita', '2026-11-20', { quando: '2026-11-20T15:00:00Z' }), e('consulta', '2026-09-18')], mais: false }]);
    expect(l.map((x) => x.chave)).toEqual(['receita:2026-11-20', 'consulta:2026-11-20', 'consulta:2026-09-18']);
  });
  it('não mostra buraco: abaixo do que uma fonte trouxe, espera a próxima página', () => {
    const consultas = { eventos: [e('consulta', '2026-11-20'), e('consulta', '2026-06-01')], mais: true };
    const papeis = { eventos: [e('documento', '2026-10-01'), e('documento', '2024-01-01')], mais: false };
    expect(junta([consultas, papeis]).map((x) => x.dia)).toEqual(['2026-11-20', '2026-10-01', '2026-06-01']);
    expect(junta([{ ...consultas, mais: false }, papeis])).toHaveLength(4);
  });
  it('o horário atendido some quando a consulta dele já está na linha, a falta não', () => {
    const c = e('consulta', '2026-11-20', { prof: 'davi' });
    const veio = e('horario', '2026-11-20', { prof: 'davi' });
    const falta = e('horario', '2026-11-20', { id: 'f', prof: 'davi', etiqueta: { t: 'Faltou', tom: 'atencao' } });
    expect(junta([{ eventos: [c, veio, falta], mais: false }]).map((x) => x.chave).sort()).toEqual(['consulta:2026-11-20', 'horario:f']);
    expect(junta([{ eventos: [veio], mais: false }])).toHaveLength(1);
  });
  it('agrupa a visita pelo dia', () => {
    expect(porDia([e('receita', '2026-11-20'), e('consulta', '2026-11-20'), e('consulta', '2026-09-18')]).map((d) => d.itens.length)).toEqual([2, 1]);
  });
  it('marca o que os outros fizeram desde a última consulta de quem abriu', () => {
    const l = [e('receita', '2026-11-20', { quem: 'Dr. Davi' }), e('dinheiro', '2026-11-20'), e('consulta', '2026-09-18', { quem: 'Dra. Marina' }), e('consulta', '2026-01-02', { quem: 'Dr. Davi' })];
    const r = desdeAUltima(l, { id: 'm', nomes: ['Dra. Marina'] }, '2026-12-22');
    expect([...r.novos]).toEqual(['receita:2026-11-20']);
    expect(desdeAUltima(l, null, '2026-12-22').novos.size).toBe(0);
  });
  it('a consulta sem texto diz isso, e a receita cancelada leva a palavra', () => {
    const l = daLinha([{ tipo: 'atendimento', id: 'a', quando: '2026-12-21T10:00:00Z', profissional: 'Dra. Marina', resumo: 'Queixa Dor de cabeça', situacao: 'encerrado' }, { tipo: 'receita', id: 'r', quando: '2026-12-21T10:00:00Z', profissional: null, resumo: 'Dipirona', situacao: 'cancelada' }], dia);
    expect(l[0]!.texto).toBe('Dor de cabeça');
    expect(l[1]!.etiqueta?.t).toBe('cancelada');
  });
  it('o que veio do sistema antigo entra na ordem dele e diz de onde veio', () => {
    const l = daLinha([{ tipo: 'trazido', id: 't', quando: '2019-03-05T03:00:00Z', profissional: 'Dr. Rui', resumo: 'Sem dor', situacao: 'evolucao', escrito: 'carnaval de 2019' }], dia);
    expect(l[0]).toMatchObject({ tipo: 'consulta', titulo: 'Evolução', quem: 'Dr. Rui', trazido: true, etiqueta: { t: 'do sistema antigo' } });
  });
  it('exame com valor fora da faixa conta quais', () => {
    const i = (nome: string, fora: 'acima' | 'dentro') => ({ nome, valor: 4.9, texto: null, unidade: null, faixa_min: null, faixa_max: null, faixa_texto: null, fora });
    const [x] = dosExames([{ id: 'x', nome: 'Hemograma', feito_em: '2026-12-03', laboratorio: null, anexo_id: null, registrado_por: '', registrado_em: '2026-12-04T10:00:00Z', retirado_em: null, retirado_motivo: null, versao: 1, itens: [i('TSH', 'acima'), i('Glicose', 'dentro')] }]);
    expect(x!.texto).toBe('TSH 4,9');
    expect(x!.etiqueta?.t).toBe('1 fora da faixa');
  });
  it('a infusão encerrada fica na história, com o que foi dado, e abre a folha', () => {
    const f = { id: 'f', situacao: 'encerrada' as const, indicacao: 'Infecção urinária', medicamentos: ['Ceftriaxona', 'Dipirona'], profissional: 'Dra. Marina', criada_em: '2026-12-20T10:00:00Z', assinada_em: '2026-12-20T10:05:00Z', encerrada_em: '2026-12-21T12:00:00Z' };
    const [a, b] = dasInfusoes([f, { ...f, id: 'g', situacao: 'suspensa' }], dia);
    expect(a).toMatchObject({ chave: 'infusao:f', tipo: 'infusao', dia: '2026-12-21', texto: 'Ceftriaxona, Dipirona. Infecção urinária', quem: 'Dra. Marina', etiqueta: undefined });
    expect(b!.etiqueta?.t).toBe('suspensa');
    expect(DA_ABA.consultas).toContain('infusao');
  });
  it('orçamento desfeito fica escrito assim, sem valor a pagar', () => {
    const o = { id: 'o', titulo: 'Clareamento', parcelas: 1, a_pagar: 50_000, profissional_id: null, criado_em: '2026-12-21T12:00:00Z', enviado_em: null };
    const [a, b] = dosOrcamentos([{ ...o, situacao: 'cancelado' }, { ...o, situacao: 'fechado' }] as Parameters<typeof dosOrcamentos>[0], (q) => q.slice(0, 10));
    expect([a!.valor, a!.etiqueta?.t, b!.valor]).toEqual([undefined, 'desfeito', 50_000]);
  });
  it('dinheiro, mensagem e horário vêm do mesmo lugar com a etiqueta certa', () => {
    const m = (tipo: 'horario' | 'dinheiro' | 'mensagem', situacao: string) => ({ tipo, id: situacao, quando: '2026-12-01T10:00:00Z', titulo: 'x', texto: null, situacao, valor: tipo === 'dinheiro' ? 35000 : null, por: null });
    expect(dosMovimentos([m('dinheiro', 'previsto'), m('mensagem', 'enviada'), m('horario', 'finalizado'), m('horario', 'faltou')], dia).map((x) => x.etiqueta?.t)).toEqual(['a receber', undefined, undefined, 'Faltou']);
  });
});
