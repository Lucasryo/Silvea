import { describe, expect, it } from 'vitest';
import { conta } from './dados';
import { alcance, deCem, escada, filaDe, paradaEm, pecasDe, piorParte, prazo, quandoDe, semLigar, tomDaSaude, type Chamado, type Estrutura, type MesDeReceita } from './empresa';
import { ACOES, ASSUNTOS, INICIO, plantaoDe, TELAS, telaDe } from './menu';

const mes: MesDeReceita = { mes: '2026-12-01', comeco: 1000, nova: 300, voltou: 0, cresceu: 100, encolheu: 50, perdida: 200, fim: 1150, recebido: 900, gasto: 400, clinicas: 5 };
const chamado = (n: number, x: Partial<Chamado>): Chamado => ({ id: String(n), n, clinica: { id: 'c', nome: 'C' }, quem: 'Bia', assunto: '', situacao: 'novo', prioridade: 'normal', dono: null, tela: null, codigo: null, registro: null, erro_id: null, criado_em: '2026-12-21T10:00:00Z', primeira_resposta_min: null, prazo_em: null, nota: null, versao: 1, ...x }) as Chamado;
const maquinas = (x: Partial<Estrutura> = {}): Estrutura => ({
  pecas: [{ id: 'servidor/a', nome: 'a', papel: '', no_ar: true, desde: null, texto: '' }, { id: 'banco', nome: 'Banco', papel: '', no_ar: true, desde: null, texto: '' }],
  replica: null, copia: { ultima: '2026-12-21T10:00:00Z', ultima_certa: true, prova: null, prova_certa: null }, ia: { ligada: false, onde: null, certas: 0, erradas: 0, ms: null }, ouvido: { ligado: false, onde: null }, falta: [], ...x,
}) as Estrutura;

describe('a receita do mês contada como história', () => {
  it('cada degrau começa onde o outro acabou, e o último chega no fim', () => {
    const d = escada(mes);
    expect(d.map((x) => x.tipo)).toEqual(['nova', 'cresceu', 'encolheu', 'perdida']);
    d.reduce((de, x) => (expect(x.de).toBe(de), x.ate), mes.comeco);
    expect(d.at(-1)!.ate).toBe(mes.fim);
  });
  it('a régua cabe tudo sem sair do lugar', () => {
    const [a, b] = alcance(mes);
    for (const x of escada(mes)) expect(Math.min(x.de, x.ate) >= a && Math.max(x.de, x.ate) <= b).toBe(true);
  });
  it('lê a retenção em centésimos de por cento', () => expect(deCem(9310)).toBe(93));
});

describe('a fila de chamados', () => {
  it('quem parou o trabalho vem antes, e o resolvido depois', () => {
    const v = filaDe([chamado(1, {}), chamado(2, { situacao: 'resolvido' }), chamado(3, { prioridade: 'parou' }), chamado(4, { situacao: 'espera_clinica', prioridade: 'parou' })]);
    expect(v.map((c) => c.n)).toEqual([3, 1, 4, 2]);
  });
  it('só cobra prazo quando a vez é nossa', () => {
    const agora = Date.parse('2026-12-21T12:00:00Z');
    expect(prazo({ situacao: 'novo', prazo_em: '2026-12-21T11:00:00Z' }, agora)?.mal).toBe(true);
    expect(prazo({ situacao: 'espera_clinica', prazo_em: '2026-12-21T11:00:00Z' }, agora)).toBeNull();
    expect(prazo({ situacao: 'novo', prazo_em: null }, agora)).toBeNull();
  });
});

describe('quem precisa de nós', () => {
  it('diz onde a chegada parou', () => {
    const f = { area: true, equipe: true, pacientes: false, agenda: true, primeiro_atendimento: false, primeiro_recebimento: false };
    expect(paradaEm(f)).toBe('pacientes');
    const quase = { ...f, pacientes: true, primeiro_atendimento: true };
    expect(paradaEm(quase, 'os_dois')).toBe('primeiro_recebimento');
    expect(paradaEm(quase, 'convenio'), 'a operadora paga semanas depois').toBeNull();
  });
  it('acha a parte que mais tira ponto', () => {
    const p = [{ nome: 'Uso', pontos: 20, de: 25, porque: '' }, { nome: 'Pagamento', pontos: 5, de: 20, porque: '' }, { nome: 'Erros', pontos: 10, de: 10, porque: '' }];
    expect(piorParte({ clinica: { id: 'c', nome: 'C' }, pontos: 35, antes: null, partes: p })?.nome).toBe('Pagamento');
    expect([30, 50, 80].map(tomDaSaude)).toEqual(['critico', 'atencao', '']);
  });
  it('separa a tarefa pelo dia', () => expect([null, '2026-12-20', '2026-12-21', '2026-12-22'].map((ate) => quandoDe({ ate }, '2026-12-21'))).toEqual(['sem', 'atrasada', 'hoje', 'depois']));
});

describe('o desenho das máquinas', () => {
  it('soma as peças que o servidor conta à parte', () => {
    expect(pecasDe(maquinas()).map((p) => p.id)).toEqual(['servidor/a', 'banco', 'reserva', 'copia', 'ia', 'ouvido']);
  });
  it('só há porta de entrada com mais de um servidor', () => {
    const v = maquinas();
    expect(pecasDe({ ...v, pecas: [...v.pecas, { ...v.pecas[0]!, id: 'servidor/b' }] })[0]!.id).toBe('entrada');
  });
  it('o que nunca foi ligado não é queda, e cópia que falhou é', () => {
    const v = maquinas();
    expect(['ia', 'ouvido', 'reserva', 'copia', 'banco'].map((id) => semLigar(v, id))).toEqual([true, true, true, false, false]);
    expect(pecasDe(maquinas({ copia: { ...v.copia, ultima_certa: false } })).find((p) => p.id === 'copia')!.no_ar).toBe(false);
  });
});

describe('o menu do painel', () => {
  it('cabe sem virar lista comprida, e cada tela aparece uma vez', () => {
    expect(ASSUNTOS.length).toBeLessThanOrEqual(5);
    expect(new Set(TELAS.map((t) => t.v)).size).toBe(TELAS.length);
    for (const a of ASSUNTOS) expect(a.l.length).toBeLessThanOrEqual(8);
  });
  it('o que é técnico fica no fim, longe do negócio', () => {
    expect(ASSUNTOS.at(-1)!.l.map((x) => x.v)).toEqual(expect.arrayContaining(['erros', 'registros', 'programa']));
    for (const a of ASSUNTOS.slice(0, -1)) expect(a.l.some((x) => ['erros', 'registros', 'programa', 'sistema', 'api'].includes(x.v))).toBe(false);
  });
  it('endereço desconhecido cai no começo, e o plantão e as ações apontam para telas que existem', () => {
    expect(telaDe('nada')).toBe(INICIO);
    for (const p of ['dono', 'operacao', 'atendimento', 'financeiro', 'leitura'] as const) for (const v of plantaoDe(p)) expect(telaDe(v).v).toBe(v);
    for (const a of ACOES) expect(TELAS.map((t) => t.v)).toContain(telaDe(a.h.split('/')[0]!).v);
  });
});

describe('a auditoria conta em português o que a equipe faz de novo', () => {
  const NOVAS = ['deu_desconto', 'mudou_chamado', 'respondeu_chamado', 'anotou_chamado', 'mudou_chegada', 'mudou_gasto', 'pos_gasto', 'tirou_gasto', 'mudou_limites_da_clinica', 'mudou_limites_do_plano', 'mudou_provedor', 'pos_tarefa', 'mudou_tarefa', 'tirou_tarefa', 'parou_ligacao', 'voltou_ligacao', 'tirou_desconto', 'criou_cupom', 'mudou_cupom', 'digitou_cupom', 'mudou_banner'];
  it.each(NOVAS)('%s', (acao) => {
    const f = conta({ id: '1', quando: '2026-12-21T10:00:00Z', quem: 'Equipe', clinica: null, acao, detalhe: { nome: 'Servidores', valor: 100, codigo: 'VERAO', por_cento: 20, meses: 3, lugar: 'faixa', titulo: 'Verão', ate: '2027-01-31', motivo: 'teste', n: 3, texto: 'ligar', de: {}, para: {}, ligado: true } } as never, []);
    expect(f).not.toMatch(/_|undefined|\[object/);
    expect(f).not.toBe(acao.replaceAll('_', ' '));
  });
});
