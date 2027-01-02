import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { sozinho } from '../assistente/regra';
import * as quemPede from './contextos';
import { entende } from './entende';

/** A mesa inteira, sem servidor: a agenda e a busca de mentira, e o caminho de verdade da frase até o botão. */
const HOJE = '2026-12-21';
const CASA = [{ id: 'n', nome: 'Nair Coelho', nome_social: null, nascimento: '1968-05-14' }, { id: 'c', nome: 'Carla Menezes', nome_social: null, nascimento: null }];
const liso = (t: string): string => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
let livres: string[] = [];
/** O que a agenda já tem pela frente. */
let marcados: unknown[] = [];
const le = vi.fn(async (u: string): Promise<unknown> => {
  if (u.startsWith('/pacientes?busca=')) {
    const w = liso(decodeURIComponent(u.split('=')[1]!)).split(' ');
    return { itens: CASA.filter((x) => w.every((y) => liso(x.nome).split(' ').some((z) => z.startsWith(y)))) };
  }
  if (u.startsWith('/agenda/vagas')) {
    const q = new URLSearchParams(u.split('?')[1]);
    const min = q.get('minuto');
    return { itens: livres.filter((x) => x.startsWith(q.get('de')!) && (!min || x.endsWith(`${String(Math.floor(Number(min) / 60)).padStart(2, '0')}:${String(Number(min) % 60).padStart(2, '0')}`))).map((x) => ({ profissional_id: 'p-davi', inicio: `${x}:00-03:00` })) };
  }
  if (u.startsWith('/agenda?')) return { compromissos: marcados };
  return { itens: [] };
});
vi.mock('../nucleo/api', () => ({ le, pede: vi.fn(), busca: () => '', recado: (e: Error) => e.message, ErroApi: class extends Error {} }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn() } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { hoje: HOJE, minuto: 620, fuso: 'America/Sao_Paulo', agora: Date.parse('2026-12-21T13:20:00Z'), areas: ['medica'], pode: () => true, tem: () => true, eu: { usuario: { id: 'bia', profissional_id: null } }, sistema: {} } }));
const turno = [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 }));
const tipos = quemPede.recepcao.tipos.map((t) => ({ ...t, duracao_min: 30 }));
const profissionais = quemPede.recepcao.profissionais.map((x) => ({ ...x, curto: x.nome, sala_id: null, tipos, expediente: turno, especialidades: [] }));
vi.mock('../agenda/estado.svelte', () => ({ agenda: { profissionais, tipos, salas: [], comps: new Map(), doDia: () => [], prof: (id: string) => profissionais.find((x) => x.id === id), duracaoDe: () => 30, nomeTipo: () => 'Consulta' } }));
vi.mock('../nucleo/conversas.svelte', () => ({ conversas: { canais: [], gente: [{ id: 'davi', nome: 'Dr. Davi Arantes' }], busca: vi.fn(), nome: () => '' } }));
vi.mock('./preco', () => ({ busca: vi.fn(), doServico: () => '', daConta: () => '' }));
const { caso } = await import('./regras');
const { pedindo } = await import('./estado.svelte');

const mesa = async (t: string, c = quemPede.recepcao) => caso(entende(t, c).passos[0]!, { ...c, aberto: null } as never).olha();

describe('nome que não existe nunca vira outra pessoa', () => {
  beforeEach(() => void (livres = ['2026-12-22T10:00', '2026-12-22T11:00']));
  it.each(['marca consulta para a Carla Souza amanhã às 10h com o Davi', 'remarca a Carla Souza para amanhã às 10', 'desmarca a Carla Souza', 'cobra 200 da Carla Souza', 'manda mensagem para a Carla Souza: traga os exames', 'abre a ficha da Carla Souza'])('%s', async (t) => {
    const c = await mesa(t);
    expect(c.pronto).toBe(false);
    expect(c.falta).toMatchObject({ k: 'quem', v: null, pede: 'Não achei Carla Souza. Quem é?', novo: 'Carla Souza', opcoes: [{ v: 'c', t: 'Carla Menezes' }] });
  });
  it.each(['atestado de 2 dias para a Carla Souza', 'pede hemograma para a Carla Souza'])('%s', async (t) => {
    expect((await mesa(t, quemPede.medica)).falta).toMatchObject({ k: 'quem', v: null });
  });
  it('quem existe segue pronto, e a palavra do pedido não atrapalha', async () => {
    const c = await mesa('marca consulta para a Nair Coelho amanhã às 10h com o Davi');
    expect([c.pronto, c.v<{ id: string }>('quem')?.id, c.r.botao(c)]).toEqual([true, 'n', 'Marcar']);
  });
  it('quem atende também: outro sobrenome pergunta quem é', async () => {
    const c = await mesa('marca consulta para a Nair amanhã às 10h com o Davi Souza');
    expect(c.pronto).toBe(false);
    expect(c.acha('prof')).toMatchObject({ v: null, pede: 'Não achei Davi Souza na equipe. Quem é?' });
    expect(c.acha('prof')?.opcoes?.[0]).toMatchObject({ v: 'p-davi' });
  });
});
it('recado para quem não é da equipe nem do cadastro diz que não achou', async () => {
  const c = await mesa('manda recado para o Fulano Pereira: ligar para o laboratório');
  expect(c.pronto).toBe(false);
  expect(c.falta).toMatchObject({ k: 'para', pede: 'Não achei Fulano Pereira. Para quem vai o recado?' });
  expect((await mesa('manda recado para a Nair: ligar para o laboratório')).falta).toMatchObject({ k: 'para', pede: 'Para quem vai o recado?' });
});
describe('quem não mexe na agenda', () => {
  it('pede à recepção com o dia e a hora no texto, sem virar prazo da tarefa', async () => {
    const c = await mesa('marca a Nair amanhã às 10', quemPede.medica);
    expect(c.r.titulo(c)).toBe('Pedir para a recepção');
    expect([c.v('texto'), c.acha('prazo')]).toEqual(['Marca a Nair amanhã às 10 (terça, 22/12)', undefined]);
    expect(sozinho(c)).toBe(true);
  });
  it('nome sem ficha não sai sozinho: mostra os parecidos e espera o toque', async () => {
    const c = await mesa('marca a Carla Souza amanhã às 10', quemPede.medica);
    expect([c.pronto, sozinho(c)]).toEqual([true, false]);
    expect(c.acha('quem')).toMatchObject({ v: null, pede: 'Não achei Carla Souza', opcoes: [{ v: 'c', t: 'Carla Menezes' }] });
  });
});
describe('a hora que não está livre', () => {
  beforeEach(() => void (livres = ['2026-12-22T10:00', '2026-12-22T11:00']));
  it('ocupada: fica por escolher, com as livres, e o encaixe é escolha', async () => {
    const c = await mesa('marca consulta para a Nair amanhã às 14h com o Davi');
    expect(c.pronto).toBe(false);
    expect(c.acha('quando')).toMatchObject({ v: null, pede: 'Amanhã, terça, 22/12 às 14:00 não está livre. Qual destas?' });
    expect(c.acha('quando')?.opcoes?.map((o) => o.t)).toEqual(['10:00', '11:00', '14:00, como encaixe']);
    await c.muda('quando', { dia: '2026-12-22', min: 840, encaixe: true }, 'Amanhã às 14:00');
    expect([c.pronto, c.r.botao(c)]).toEqual([true, 'Marcar o encaixe']);
  });
  it('fora do expediente: diz, e o botão é marcar mesmo assim', async () => {
    const c = await mesa('marca consulta para a Nair amanhã às 20h com o Davi');
    expect(c.acha('quando')?.confere).toMatch(/^Fora do expediente\./);
    expect(c.r.botao(c)).toBe('Marcar mesmo assim');
    await c.muda('quando', { dia: '2026-12-22', min: 600 }, 'Amanhã às 10:00');
    expect(c.r.botao(c)).toBe('Marcar');
    await c.muda('quando', { dia: '2026-12-26', min: 600 }, 'Sábado às 10:00');
    expect([c.r.botao(c), c.acha('quando')?.confere]).toEqual(['Marcar mesmo assim', 'Fora do expediente. Não atende no sábado.']);
  });
  it('hora de hoje que já passou não segue calada', async () => {
    const c = await mesa('marca consulta para a Nair hoje às 8h com o Davi');
    expect(c.acha('quando')?.confere).toMatch(/^08:00 já passou\./);
    expect(c.r.botao(c)).toBe('Marcar mesmo assim');
  });
});
describe('o atestado é o que a profissão pode dar', () => {
  const de = (area: 'dias' | 'texto' | false) => ({ ...quemPede.medica, atesta: area });
  it('psicologia e veterinária não pedem dias, e quem não atesta não promete', async () => {
    expect((await mesa('atestado para a Nair', de('texto'))).acha('dias')).toBeUndefined();
    expect((await mesa('atestado para a Nair', de('dias'))).falta).toMatchObject({ k: 'dias' });
    expect(entende('atestado de 2 dias para a Nair', de(false)).passos).toEqual([]);
    expect(entende('declaração de comparecimento para a Nair', de(false)).passos[0]).toMatchObject({ faz: 'atestado' });
  });
});
describe('pedir o retorno sem a pessoa na agenda de hoje', () => {
  it('vira tarefa com o dia e a hora de preferência, e diz isso antes', async () => {
    const c = await mesa('retorno da Nair em 15 dias às 14h', quemPede.medica);
    expect(c.pronto).toBe(true);
    expect(c.r.diz(c)).toBe('Sem atendimento seu na agenda de hoje, o pedido vira uma tarefa para a recepção.');
    expect([c.v('hora'), c.acha('hora')?.confere]).toEqual(['às 14:00', undefined]);
  });
});
describe('receber sem horário hoje', () => {
  it('abre o recebimento da ficha, com o valor dito', async () => {
    const c = await mesa('recebe 150 da Nair no pix');
    expect([c.pronto, c.nao, c.v('valor')]).toEqual([true, '', 15000]);
    vi.spyOn(pedindo, 'preenche').mockImplementation(() => {});
    await c.r.leva!(c);
    expect(le).toHaveBeenLastCalledWith('/balcao/paciente/n');
    expect(pedindo.receber).toMatchObject({ caminho: 'paciente/n', valor: 15000 });
    expect(pedindo.receber?.compromisso).toBeUndefined();
  });
});
describe('mudar de horário', () => {
  // Nair está na quarta às 15h, com o Davi. O relógio anda porque a agenda fica guardada por alguns segundos.
  let volta = 0;
  beforeEach(() => void vi.useFakeTimers({ toFake: ['Date'], now: Date.now() + 60_000 * ++volta }));
  afterEach(() => void vi.useRealTimers());
  beforeEach(() => void (marcados = [{ id: 'h1', paciente: { id: 'n', nome: 'Nair Coelho' }, profissional_id: 'p-davi', tipo_id: 't-consulta', inicio: '2026-12-23T15:00:00-03:00', situacao: 'marcado' }]));
  afterEach(() => void (marcados = []));
  it('semana que vem no mesmo horário: no mesmo dia da semana e na mesma hora', async () => {
    livres = ['2026-12-28T09:00', '2026-12-30T15:00'];
    const c = await mesa('passa a nair pra semana que vem mesmo horario');
    expect(c.acha('quando')?.v).toMatchObject({ dia: '2026-12-30', min: 900 });
  });
  it('mudou só a hora: fica no dia em que ela já está', async () => {
    livres = ['2026-12-21T16:00', '2026-12-23T16:00'];
    const c = await mesa('muda a nair pras 16h');
    expect(c.acha('quando')?.v).toMatchObject({ dia: '2026-12-23', min: 960 });
  });
});
it('cancela tudo: fecha o dia e diz que quem já está marcado continua', async () => {
  const c = await mesa('cancela tudo de amanha q vou viajar', quemPede.dona);
  expect(c.r.diz(c)).toContain('Quem já está marcado continua');
});
describe('tentar de novo', () => {
  it('o mesmo pedido leva o mesmo número, e outro conteúdo, outro', async () => {
    const c = await mesa('marca consulta para a Nair amanhã às 10h com o Davi');
    expect(c.id('marca', 'n', 1)).toBe(c.id('marca', 'n', 1));
    expect(c.id('marca', 'n', 1)).not.toBe(c.id('marca', 'n', 2));
  });
});

describe('dia que não serve', () => {
  beforeEach(() => void (livres = ['2026-12-22T10:00', '2026-12-22T11:00']));
  it('31/02 não vira outro dia: pergunta', async () => {
    const c = await mesa('marca consulta para a Nair Coelho 31/02 às 10h com o Davi');
    expect([c.pronto, sozinho(c)]).toEqual([false, false]);
    expect(c.acha('quando')).toMatchObject({ v: null, pede: '31/02 não existe. Que dia?', trecho: '31/02' });
  });
  it('ontem já passou, e o pedido segue sendo de marcar', async () => {
    const c = await mesa('marca consulta para a Nair Coelho ontem às 10h com o Davi');
    expect(c.acha('quando')).toMatchObject({ v: null, pede: 'Ontem já passou. Que dia?' });
    expect(entende('a Nair veio ontem às 10h', quemPede.recepcao).passos).toEqual([]);
    expect(entende('marcou a Nair ontem', quemPede.recepcao).passos).toEqual([]);
  });
});
