import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import * as papeis from '../faz/contextos';
import type { Contexto } from '../faz/entende';
import { hora, somaDias } from '../nucleo/tempo';
import type { Permissao } from '../nucleo/tipos';
import { prontos } from '../receita/separa';

/** Frases que a clínica fala e o Assistente não entendia, ou respondia outra coisa. Hoje é quarta, 30/12/2026, 10:20. */
const HOJE = '2026-12-30', F = 'America/Sao_Paulo';
const QUI = '2026-12-31', SEG = '2027-01-04', TER = '2027-01-05';
let LIVRES = [480, 540, 600, 660, 840, 900, 960], desligado = '';
const mudou: [string, string][] = [], enviou: [string, unknown][] = [];
let eu: Contexto = papeis.recepcao;
const gente = ['Nair Coelho', 'João Salles', 'Ângela Moura', 'Bruno Lessa', 'Rosa Antunes', 'Caio Brandão', 'Teresa Vilela', 'Selma Duarte', 'Igor Matos', 'Jussara Reis', 'Rui Lemos', 'Dalva Pires', 'Marta Dias', 'Joana Tavares', 'Lívia Monteiro', 'Karina Brandão', 'Helena Prado', 'Artur Lins'].map((nome, i) => ({ id: `pa${i}`, nome, nome_social: null, nascimento: '1970-05-10' }));
const liso = (t: string): string => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const comp = (i: number, dia: string, h: string, prof: string, situacao: string): Record<string, unknown> => ({ id: `h${i}-${dia}`, paciente: gente[i], profissional_id: prof, sala_id: null, tipo_id: 't-consulta', inicio: `${dia}T${h}:00-03:00`, fim: `${dia}T${h.slice(0, 2)}:30:00-03:00`, situacao, versao: 1 });
const comps = [
  comp(0, HOJE, '09:00', 'p-marina', 'marcado'), comp(1, HOJE, '10:00', 'p-davi', 'confirmado'), comp(2, HOJE, '11:00', 'p-marina', 'marcado'), comp(3, HOJE, '15:00', 'p-davi', 'marcado'),
  comp(6, QUI, '10:00', 'p-marina', 'marcado'), comp(4, TER, '09:00', 'p-marina', 'marcado'), comp(5, TER, '14:00', 'p-davi', 'marcado'), comp(4, '2026-12-29', '09:00', 'p-marina', 'finalizado'), comp(5, '2026-12-29', '10:00', 'p-davi', 'finalizado'),
];
const diaDe = (c: Record<string, unknown>): string => String(c.inicio).slice(0, 10);
const tipos = papeis.recepcao.tipos.map((t) => ({ ...t, duracao_min: 30 }));
const profissionais = papeis.recepcao.profissionais.map((x) => ({ ...x, curto: x.nome, sala_id: null, tipos, especialidades: [], expediente: [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 })) }));
const le = async (u: string): Promise<unknown> => {
  const [onde, q] = [u.split('?')[0]!, new URLSearchParams(u.split('?')[1])];
  if (onde === '/pacientes') { const b = liso(q.get('busca')!).split(/\s+/); return { itens: gente.filter((x) => b.every((w) => liso(x.nome).split(' ').some((n) => n.startsWith(w)))) }; }
  if (/^\/pacientes\/pa\d+$/.test(onde)) return gente.find((x) => onde.endsWith(x.id));
  if (onde.endsWith('/pagamentos')) return { itens: [{ lancamento_id: 'l1', dia: HOJE, descricao: 'Consulta', valor: 35000, recibo: 12 }, { lancamento_id: 'l2', dia: '2026-11-03', descricao: 'Exame', valor: 9000 }] };
  if (onde.endsWith('/exames')) return { itens: [{ id: 'e1', nome: 'TSH', feito_em: '2026-12-02', retirado_em: null }, { id: 'e2', nome: 'Errado', feito_em: '2026-12-20', retirado_em: '2026-12-21' }] };
  if (onde === '/repasses') return { fechado: null, itens: [{ profissional: { id: 'p-marina', nome: 'Dra. Marina Falcão', curto: 'Dra. Marina' }, a_receber: 420000, linhas: 12 }, { profissional: { id: 'p-davi', nome: 'Dr. Davi Arantes', curto: 'Dr. Davi' }, a_receber: 100000, linhas: 3 }] };
  if (onde === '/caixa') return { cursor: null, itens: [['pix', 5000], ['pix', 7000], ['credito', 90000]].map(([forma, valor], i) => ({ id: `c${i}`, tipo: 'entrada', situacao: 'confirmado', forma, valor, descricao: 'Consulta', paciente: null, convenio: null, dia: HOJE })) };
  if (/movimentos|linha|alergias|devedores/.test(onde)) return { itens: [] };
  if (onde === '/agenda/vagas') {
    const de = q.get('de')!, minuto = q.get('minuto');
    return { itens: Array.from({ length: Number(q.get('dias')) }, (_, i) => somaDias(de, i)).flatMap((d) => LIVRES.filter((m) => !minuto || m === Number(minuto)).map((m) => ({ profissional_id: q.get('profissional_id'), inicio: `${d}T${hora(m)}:00-03:00` }))) };
  }
  if (onde.startsWith('/agenda/compromissos/')) return comps.find((c) => onde.endsWith(String(c.id)));
  if (onde === '/agenda') return { profissionais, tipos, compromissos: comps.filter((c) => diaDe(c) >= q.get('de')! && diaDe(c) <= q.get('ate')!) };
  if (onde === '/caixa/maiores') return { quantos: 0, soma: 0, itens: [] };
  if (onde.startsWith('/balcao')) return { tem_pix: true, convenio: null, recebidas: [], abertas: [], feitos: [], preco: null, tipo: 'Consulta' };
  if (onde === '/assistente/jeito') return { versao: 1, fundo: 'dia', chama: '', antes: false, atalhos: [] };
  return { itens: [] };
};
vi.mock('../nucleo/api', () => ({ le, pede: vi.fn(async (_: string, u: string, c: unknown) => (enviou.push([u, c]), {})), busca: (o: Record<string, string>) => `?${new URLSearchParams(o).toString()}`, recado: (e: Error) => e.message, ehErro: () => false, ErroApi: class extends Error {} }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn(), pedacos: [] } }));
vi.mock('../nucleo/sessao.svelte', () => ({
  aoVivo: { ouve: () => () => {} },
  sessao: { hoje: HOJE, minuto: 620, fuso: F, agora: Date.parse(`${HOJE}T13:20:00Z`), areas: ['medica'], jeito: 'equipe', clinica: { nome: 'Lumiar' }, sistema: { receita: true, exame: true, alergia: true }, pode: (p: Permissao) => eu.pode(p), tem: (m: string) => m !== 'ia_conversa' && m !== desligado, get eu() { return { usuario: eu.eu }; } },
}));
vi.mock('../agenda/estado.svelte', () => ({ agenda: {
  profissionais, tipos, salas: [], comps: new Map(comps.map((c) => [c.id, c])), catalogo: { motivos: [], tipos }, buscaCatalogo: async () => {}, aplica: () => {}, doDia: (d: string) => comps.filter((c) => diaDe(c) === d),
  prof: (id: string) => profissionais.find((x) => x.id === id), duracaoDe: () => 30, nomeTipo: () => 'Consulta', espera: [], buscaEspera: async () => {}, poeNaEspera: async (m: unknown) => (enviou.push(['espera', m]), null), marca: async () => null, move: async (id: string, l: { inicio: string }) => (mudou.push([id, l.inicio]), true), passa: async () => true,
} }));
vi.mock('../nucleo/conversas.svelte', () => ({ conversas: { canais: [{ id: 'geral', nome: 'Geral', pessoas: [1, 2, 3, 4], direta: false }, { id: 'rec', nome: 'Recepção', pessoas: [1], direta: false }], gente: papeis.recepcao.equipe, busca: vi.fn(), nome: (x: { nome: string }) => x.nome } }));
vi.mock('../faz/preco', () => ({ busca: vi.fn(), doServico: () => '', daConta: () => '' }));
const { conversa } = await import('./conversa.svelte');

beforeAll(async () => {
  vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(`${HOJE}T13:20:00Z`) });
  await prontos();
});
beforeEach(() => {
  eu = papeis.recepcao;
  desligado = '';
  LIVRES = [480, 540, 600, 660, 840, 900, 960];
  mudou.length = enviou.length = 0;
});
const fala = async (t: string, quem = eu): Promise<(typeof conversa.falas)[number]> => {
  eu = quem;
  conversa.comeca();
  conversa.nova();
  await conversa.manda(t);
  return conversa.falas.at(-1)!;
};
/** O que a pessoa lê: a resposta, o aviso, ou o cartão com os campos. */
const diz = async (t: string, quem = eu): Promise<string> => {
  const f = await fala(t, quem), c = f.c!, k = f.caso;
  if (c.t === 'diz') return `diz: ${c.texto}${c.sugere ? ` [${c.sugere.join('|')}]` : ''}`;
  if (c.t === 'resposta') return `resposta: ${f.resposta!.frase} ${f.resposta!.sub}`.trim();
  return k ? `${k.faz} ${c.t === 'pedido' ? c.fim : c.t}: ${k.campos.map((x) => `${x.k}=${x.v === null ? `?${x.pede}` : x.t}`).join('; ')}${k.nao ? ` NÃO ${k.nao}` : ''}` : c.t;
};

describe('pergunta: responde exatamente, ou diz que não sabe', () => {
  const { financeiro, medica, recepcao } = papeis;
  it.each([
    ['quanto a Dra. Marina tem pra receber?', financeiro, /^resposta: Dra\. Marina tem R\$\s4\.200 para receber em dezembro/],
    ['quanto entrou de pix hoje?', financeiro, /^resposta: Entraram R\$\s120 de Pix hoje/],
    ['quem vem amanhã, aliás, na terça?', recepcao, /^resposta: 2 horários marcados na terça/],
    ['quem vem amanhã, não, na terça?', recepcao, /^resposta: 2 horários marcados na terça/],
    ['quanto o Bruno pagou hoje?', financeiro, /^resposta: Bruno pagou R\$\s350 hoje/],
    ['imprime o recibo do Bruno', recepcao, /^resposta: O recibo de Bruno sai na ficha/],
    ['quem é o próximo paciente?', medica, /^resposta: Agora é .*10:00|^resposta: Agora é Ângela Moura, às 11:00/],
    ['chama o próximo', recepcao, /^resposta: Agora é João Salles, às 10:00.*Ainda não chegou/],
    ['me mostra os exames da Rosa', medica, /^resposta: 1 exame na ficha de Rosa\. O último é de 2 de dezembro|^resposta: 1 exame na ficha de Rosa\. O último é de 02\/12/],
    ['qual o faturamento do mês passado comparado com novembro?', financeiro, /^diz: Isto eu não sei responder com exatidão/],
    ['quanto falta receber do Convênio Cedro?', financeiro, /^diz: Isto eu não sei responder com exatidão/],
    ['quem mexeu na agenda da Nair hoje?', recepcao, /^diz: Isto eu não sei contar por aqui/],
    ['quantos pacientes o Zacarias tem amanhã?', recepcao, /^diz: Isto eu não sei responder com exatidão.*Zacarias/],
  ] as const)('%s', async (t, quem, certo) => expect(await diz(t, quem)).toMatch(certo));
});
describe('pedidos que ele não entendia', () => {
  it('a agenda inteira de um dia para outro: mostra a lista, e nada muda antes do toque', async () => {
    LIVRES = [600, 840, 900];
    comps.push(comp(7, QUI, '10:00', 'p-davi', 'marcado'), comp(8, QUI, '11:00', 'p-davi', 'confirmado'), comp(9, QUI, '11:30', 'p-davi', 'cancelado'));
    try {
      const f = await fala('remarca todos do Davi de amanhã pra segunda');
      expect(f.c).toMatchObject({ t: 'lote', fim: 'aberto', muda: SEG, nomes: ['Selma Duarte', 'Igor Matos'] });
      expect(f.lote!.map((x) => x.hora)).toEqual(['10:00, na mesma hora', '11:00 vira 14:00']);
      expect(mudou, 'só depois do toque').toEqual([]);
      f.tira = [f.lote![0]!.id];
      await conversa.vaiLote(f);
      expect(mudou.map(([id]) => id), 'quem saiu da lista não muda').toEqual([`h8-${QUI}`]);
      expect(mudou[0]![1]).toMatch(/^2027-01-04T(14:00|17:00)/);
      LIVRES = [];
      expect(await diz('remarca todos do Davi de amanhã pra segunda')).toMatch(/^diz: Nada mudou: não há vaga.*Selma Duarte, 10:00; Igor Matos, 11:00/);
    } finally {
      comps.length -= 3;
    }
  });
  it.each([
    ['remarca todos do Zacarias de amanhã pra segunda', /zacarias.*não é o nome/],
    ['remarca todos do Davi pra segunda', /De que dia eles saem/],
    ['remarca todos do Davi de amanhã', /Para que dia eles vão/],
  ])('lote sem o que falta pergunta: %s', async (t, certo) => {
    expect(await diz(t)).toMatch(certo);
    expect(mudou).toEqual([]);
  });
  it('quem vai se atrasar vira recado para quem atende, com a hora dela, e espera o toque', async () => {
    comps.push(comp(6, HOJE, '11:30', 'p-davi', 'marcado'));
    try {
      expect(await diz('a Teresa vai chegar atrasada')).toBe('recado aberto: quem=Teresa Vilela; para=Dr. Davi Arantes; texto=Teresa Vilela, das 11:30, vai chegar depois da hora.');
      expect(await diz('a Teresa vai atrasar 20 minutos')).toContain('vai chegar 20 minutos depois.');
    } finally {
      comps.length -= 1;
    }
    expect(await diz('a Teresa vai chegar atrasada')).toContain('não tem horário para chegar hoje');
  });
  it('lista de espera: com quem e quando, e só no toque', async () => {
    const f = await fala('põe a Joana na lista de espera da Marina de manhã');
    expect(f.caso!.faz).toBe('espera');
    expect(enviou.some(([u]) => u === 'espera')).toBe(false);
    await conversa.vai(f);
    expect(enviou.find(([u]) => u === 'espera')![1]).toMatchObject({ profissional_id: 'p-marina', periodos: ['manha'], dias: null, preferencia: null });
  });
  it('cadastrar abre a ficha nova com nome e telefone, e avisa de quem já tem', async () => {
    const novo = async (t: string): Promise<unknown> => (await fala(t)).caso!.campos.find((x) => x.k === 'quem');
    expect(await novo('cadastra o paciente Evaldo Guimarães, telefone 11 97777-1234')).toMatchObject({ v: null, pede: 'Ficha nova para Evaldo Guimarães', novo: expect.stringMatching(/^Evaldo Guimarães, .*97777/) as string });
    expect(await novo('cadastra a Nair Coelho')).toMatchObject({ v: null, opcoes: [expect.objectContaining({ v: 'pa0' })] });
  });
  it('a mãe da paciente não é a paciente', async () => expect(await diz('marca a mãe da Helena Prado consulta com a Marina dia 20 às 15h')).toContain('quem=?Qual é o nome da mãe de Helena Prado?'));
  it('despesa de todo mês repete', async () => expect(await diz('lança aluguel de 5000 todo dia 10', papeis.financeiro)).toMatch(/^despesa aberto: .*dia=Domingo, 10\/01; .*mensal=todo mês/));
  it('"mais cedo" não escolhe a hora: mostra as de antes da dela', async () => {
    const f = await fala('põe a Ângela mais cedo'), q = f.caso!.campos.find((x) => x.k === 'quando')!;
    expect(q.v).toBeNull();
    expect(q.opcoes!.map((o) => o.t)).toEqual(expect.arrayContaining([expect.stringContaining('10:00')]));
    expect(q.opcoes!.some((o) => /1[1-9]:/.test(o.t))).toBe(false);
  });
});
describe('"o seu acesso não inclui" só quando é verdade', () => {
  it.each([
    ['cobra 350 da Ângela no pix', 'pix', /não está em uso nesta clínica/],
    ['manda recado pra Paula: chegou o material', 'recados', /não está em uso nesta clínica/],
    ['quanto a Dra. Marina tem pra receber?', 'repasses', /O repasse não está em uso/],
  ])('recurso desligado: %s', async (t, modulo, certo) => {
    desligado = modulo;
    const r = await diz(t, papeis.dona);
    expect(r).toMatch(certo);
    expect(r).not.toContain('seu acesso');
  });
  it('a recepção faz a declaração de comparecimento', async () => expect(await diz('declaração de comparecimento para Lívia')).toMatch(/^atestado/));
  it('receita é de quem atende, e não do acesso', async () => expect(await diz('receita dipirona 500 mg para a Nair')).toMatch(/é com quem atende/));
});
