import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { sozinho } from '../assistente/regra';
import { prontos } from '../receita/separa';
import * as quem from './contextos';
import { entende } from './entende';

/** O Assistente lê a frase de remédio, de retorno e de cobrança com a mesma regra da folha: o que não entendeu, pergunta. */
const HOJE = '2026-12-21', JOAO = { id: 'j', nome: 'João Salles', nome_social: null, nascimento: null };
let balcao: Record<string, unknown> = {};
let livres: string[] = [];
let doDia: unknown[] = [];
const le = vi.fn(async (u: string): Promise<unknown> => {
  if (u.startsWith('/pacientes?busca=')) return { itens: /jo[aã]o/i.test(decodeURIComponent(u)) ? [JOAO] : [] };
  if (u.startsWith('/agenda/vagas')) return { itens: livres.filter((x) => x.startsWith(new URLSearchParams(u.split('?')[1]).get('de')!)).map((x) => ({ profissional_id: 'p-davi', inicio: `${x}:00-03:00` })) };
  if (u.startsWith('/agenda?')) return { compromissos: [] };
  if (u.startsWith('/balcao')) return balcao;
  return { itens: [] };
});
vi.mock('../nucleo/api', () => ({ le, pede: vi.fn(), busca: () => '', recado: (e: Error) => e.message, ErroApi: class extends Error {} }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn() } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { hoje: HOJE, minuto: 620, fuso: 'America/Sao_Paulo', agora: Date.parse('2026-12-21T13:20:00Z'), areas: ['medica'], pode: () => true, tem: () => true, eu: { usuario: { id: 'bia', profissional_id: null } }, sistema: { receita: true } } }));
const tipos = quem.recepcao.tipos.map((t) => ({ ...t, duracao_min: 30 }));
const profissionais = quem.recepcao.profissionais.map((x) => ({ ...x, curto: x.nome, sala_id: null, tipos, expediente: [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 })), especialidades: [] }));
vi.mock('../agenda/estado.svelte', () => ({ agenda: { profissionais, tipos, salas: [], comps: new Map(), doDia: () => doDia, prof: (id: string) => profissionais.find((x) => x.id === id), duracaoDe: () => 30, nomeTipo: () => 'Consulta' } }));
vi.mock('../nucleo/conversas.svelte', () => ({ conversas: { canais: [], gente: [], busca: vi.fn(), nome: () => '' } }));
vi.mock('./preco', () => ({ busca: vi.fn(), doServico: () => '', daConta: () => '' }));
const { caso } = await import('./regras');
const mesa = async (t: string, c = quem.recepcao) => caso(entende(t, c).passos[0]!, { ...c, aberto: null } as never).olha();
beforeAll(() => prontos());
beforeEach(() => void vi.useFakeTimers({ toFake: ['Date'], now: Date.parse('2026-12-21T13:20:00Z') }));
afterEach(() => void vi.useRealTimers());

describe('renovar a receita de alguém', () => {
  it.each(['renova a receita do João', 'renovar receita do João', 'renova a última receita do João'])('%s: a última dele, e João não é remédio', (t) => {
    const p = entende(t, quem.medica).passos[0]!;
    expect([p.faz, p.quem?.v, p.repete?.v, p.remedios]).toEqual(['receita', 'João', true, undefined]);
  });
  it('com o remédio dito, vai só ele', () => {
    const p = entende('renova a receita de losartana do João', quem.medica).passos[0]!;
    expect([p.repete, p.quem?.v, p.remedios?.map((x) => x.nome)]).toEqual([undefined, 'João', ['Losartana']]);
  });
});
describe('o que não foi entendido aparece no cartão', () => {
  it.each([['receita amoxicilina 500 mg 1cp de 8/8h por 7 dias e Nebacetin 2x/dia para o João', /nebacetin/i], ['receita dipirona 500 mg 1cp 6/6h para o João; salbutamol 2 jatos se falta de ar', /salbutamol/i]])('%s', async (t, nome) => {
    const c = await mesa(t, quem.medica), r = c.campos.filter((x) => x.jeito === 'remedio');
    expect([c.p.sobrou, ...r.map((x) => x.confere ?? ''), ...r.map((x) => (x.v as { nome: string } | null)?.nome ?? '')].join(' ')).toMatch(nome);
  });
  it('a data nunca vira intervalo, e o cartão mostra o pedaço que sobrou', async () => {
    const c = await mesa('receita losartana 50 mg 1 comprimido 06/01 xyz 7 para o João', quem.medica);
    expect(c.campos.filter((x) => x.jeito === 'remedio').every((x) => x.confere)).toBe(true);
    expect(JSON.stringify(c.campos.map((x) => x.t))).not.toMatch(/6 em|em 1 hora/);
  });
  it('fora do catálogo, a unidade é a da frase ou fica por dizer', async () => {
    const un = async (t: string): Promise<string> => ((await mesa(t, quem.medica)).campos.find((x) => x.jeito === 'remedio')!.v as { unidade: string }).unidade;
    expect([await un('receita Xilaroba 10 mg 2 jatos por dia para o João'), await un('receita Xilaroba 10 mg à noite para o João')]).toEqual(['jato', '']);
  });
});
describe('retorno sem hora', () => {
  beforeEach(() => void (livres = ['2027-01-05T08:00', '2027-01-05T09:00']));
  it('pergunta a hora entre as livres do dia, e nada se marca sozinho', async () => {
    const c = await mesa('retorno do João em 15 dias com o Davi');
    expect(c.pronto).toBe(false);
    expect(c.acha('quando')).toMatchObject({ v: null, opcoes: [{ v: '2027-01-05T480' }, { v: '2027-01-05T540' }] });
    expect(c.acha('quando')?.pede).toContain('a que horas?');
    expect(sozinho(c)).toBe(false);
  });
  it('só o dia dito nunca marca sozinho, seja retorno ou consulta', async () => {
    const c = await mesa('marca consulta para o João dia 05/01 com o Davi');
    expect(sozinho(c)).toBe(false);
  });
  it('com a hora dita, segue como antes', async () => {
    livres = ['2027-01-05T14:00'];
    expect((await mesa('retorno do João em 15 dias às 14h com o Davi')).acha('quando')?.v).toEqual({ dia: '2027-01-05', min: 840 });
  });
});
describe('cobrar no Pix visita já paga', () => {
  it('diz que está paga antes de criar outra conta, e o cartão espera o toque', async () => {
    doDia = [{ id: 'h1', paciente: JOAO, profissional_id: 'p-davi', tipo_id: tipos[0]!.id, situacao: 'finalizado', inicio: '2026-12-21T12:00:00Z', fim: '2026-12-21T12:30:00Z' }];
    balcao = { tem_pix: true, convenio: null, recebidas: [{ daqui: true, valor: 20000 }], abertas: [], feitos: [], preco: null, tipo: 'Consulta' };
    const c = await mesa('cobra o João 200 reais no pix');
    expect(c.faz).toBe('pix');
    expect(c.acha('valor')).toMatchObject({ v: 20000, confere: expect.stringContaining('já está paga') });
    expect(sozinho(c)).toBe(false);
  });
});
