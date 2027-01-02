import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as papeis from '../faz/contextos';
import { diaDaSemana, hora, partes, SEMANA, somaDias } from '../nucleo/tempo';
import type { Permissao } from '../nucleo/tipos';

/**
 * O dia e a hora que a pessoa disse são lei. Aqui sai um sorteio de frases contra agendas cheias, e o que se confere é o que
 * foi gravado: ou é o dia e a hora ditos, ou nada foi gravado e o Assistente perguntou. Hoje é terça, 05/01/2027, 10:20.
 */
const HOJE = '2027-01-05', F = 'America/Sao_Paulo';
let semente = 20270105;
const sorte = (n: number): number => {
  semente = (semente * 48271) % 2147483647;
  return semente % n;
};
const um = <T,>(l: readonly T[]): T => l[sorte(l.length)]!;

/** Por dia, as horas livres. Dia que não está aqui está cheio. */
let livres = new Map<string, number[]>();
const gravou: { dia: string; min: number; encaixe?: boolean }[] = [];
const anota = (inicio: string, encaixe?: boolean): void => void gravou.push({ ...partes(inicio, F), ...(encaixe && { encaixe }) });
const gente = ['Nair Coelho', 'Bruno Lessa', 'Rosa Antunes'].map((nome, i) => ({ id: `pa${i}`, nome, nome_social: null, nascimento: '1970-05-10' }));
const liso = (t: string): string => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const comps = gente.map((paciente, i) => ({ id: `h${i}`, paciente, profissional_id: 'p-marina', sala_id: null, tipo_id: 't-consulta', inicio: `2027-01-0${6 + i}T09:00:00-03:00`, fim: `2027-01-0${6 + i}T09:30:00-03:00`, situacao: 'marcado', versao: 1 }));
const tipos = papeis.recepcao.tipos.map((t) => ({ ...t, duracao_min: 15 }));
const profissionais = papeis.recepcao.profissionais.map((x) => ({ ...x, curto: x.nome, sala_id: null, tipos, especialidades: [], expediente: [0, 1, 2, 3, 4, 5, 6].map((dia) => ({ dia, de_min: 420, ate_min: 1200 })) }));
const le = async (u: string): Promise<unknown> => {
  const [onde, q] = [u.split('?')[0]!, new URLSearchParams(u.split('?')[1])];
  if (onde === '/pacientes') return { itens: gente.filter((x) => liso(q.get('busca')!).split(/\s+/).every((w) => liso(x.nome).split(' ').some((n) => n.startsWith(w)))) };
  if (onde === '/agenda/vagas') {
    const m = q.get('minuto');
    return { itens: Array.from({ length: Number(q.get('dias')) }, (_, i) => somaDias(q.get('de')!, i)).flatMap((d) => (livres.get(d) ?? []).filter((x) => !m || x === Number(m)).map((x) => ({ profissional_id: q.get('profissional_id'), inicio: `${d}T${hora(x)}:00-03:00` }))) };
  }
  if (onde === '/agenda') return { profissionais, tipos, compromissos: comps };
  if (onde === '/assistente/jeito') return { versao: 1, fundo: 'dia', chama: '', antes: false, atalhos: [] };
  return { itens: [] };
};
const pede = vi.fn(async (_: string, u: string, b?: { prazo?: string | null }) => (u === '/tarefas' && b?.prazo && anota(b.prazo), {}));
vi.mock('../nucleo/api', () => ({ le, pede, busca: () => '', recado: (e: Error) => e.message, ehErro: () => false, ErroApi: class extends Error {} }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn(), pedacos: [] } }));
vi.mock('../nucleo/sessao.svelte', () => ({
  aoVivo: { ouve: () => () => {} },
  sessao: { hoje: HOJE, minuto: 620, fuso: F, agora: Date.parse(`${HOJE}T13:20:00Z`), areas: ['medica'], jeito: 'equipe', clinica: { nome: 'Lumiar' }, sistema: { receita: true, exame: true }, pode: (p: Permissao) => papeis.recepcao.pode(p), tem: (m: string) => m !== 'ia_conversa', eu: { usuario: papeis.recepcao.eu } },
}));
vi.mock('../agenda/estado.svelte', () => ({ agenda: {
  profissionais, tipos, salas: [], comps: new Map(), catalogo: { motivos: [], tipos }, buscaCatalogo: async () => {}, aplica: () => {}, doDia: () => [], prof: (id: string) => profissionais.find((x) => x.id === id), duracaoDe: () => 15, nomeTipo: () => 'Consulta',
  marca: async (x: { inicio: string; encaixe: boolean }) => (anota(x.inicio, x.encaixe), null), move: async (_: string, x: { inicio: string }) => (anota(x.inicio), true), passa: async () => true,
} }));
vi.mock('../nucleo/conversas.svelte', () => ({ conversas: { canais: [], gente: papeis.recepcao.equipe, busca: vi.fn(), nome: () => '' } }));
vi.mock('../faz/preco', () => ({ busca: vi.fn(), doServico: () => '', daConta: () => '' }));
vi.mock('../nucleo/telas', () => ({ TELAS: [], doSistema: () => [] }));
const { conversa } = await import('./conversa.svelte');

/** O dia como se fala, com a data que ele quer dizer. */
const DIAS: (() => [string, string])[] = [
  () => ['hoje', HOJE], () => ['amanhã', somaDias(HOJE, 1)], () => ['depois de amanhã', somaDias(HOJE, 2)],
  ...['daqui a', 'em', 'daqui'].map((j) => (): [string, string] => { const n = 1 + sorte(40); return [`${j} ${n} ${n === 1 ? 'dia' : 'dias'}`, somaDias(HOJE, n)]; }),
  ...['daqui a', 'em'].map((j) => (): [string, string] => { const n = 1 + sorte(5); return [`${j} ${n} ${n === 1 ? 'semana' : 'semanas'}`, somaDias(HOJE, n * 7)]; }),
  () => ['daqui a 1 mês', somaDias(HOJE, 30)],
  () => { const d = somaDias(HOJE, 1 + sorte(45)); return [`dia ${Number(d.slice(8))}/${d.slice(5, 7)}`, d]; },
  () => { const d = somaDias(HOJE, 1 + sorte(24)); return [`no dia ${Number(d.slice(8))}`, d]; },
  () => { const d = somaDias(HOJE, 1 + sorte(6)), s = SEMANA[diaDaSemana(d)]!; return [`${/o$/.test(s) ? 'no' : 'na'} ${s}`, d]; },
];
const HORAS: (() => [string, number])[] = [
  () => { const h = 7 + sorte(12); return [`às ${h}h`, h * 60]; },
  () => { const h = 7 + sorte(12), m = um([15, 30, 45]); return [`às ${h}h${m}`, h * 60 + m]; },
  () => { const h = 7 + sorte(12), m = um([15, 30, 45]); return [`às ${h}:${m}`, h * 60 + m]; },
  () => { const h = 1 + sorte(6); return [`às ${h} da tarde`, (h + 12) * 60]; },
  () => { const h = 8 + sorte(4); return [`às ${h} e meia`, h * 60 + 30]; },
];
const ABRE = ['marca a Nair com a Marina', 'marca consulta para o Bruno com o Davi', 'agenda a Rosa com a Dra. Marina', 'marca retorno da Nair com a Marina', 'remarca o Bruno para', 'passa a consulta da Rosa para', 'me lembra de ligar para o laboratório'];
function cheias(dia: string, min: number): void {
  livres = new Map();
  for (let i = 0; i < 70; i++) {
    const d = somaDias(HOJE, i);
    const l = Array.from({ length: 48 }, (_, k) => 420 + k * 15).filter(() => sorte(10) === 0);
    if (sorte(3)) livres.set(d, l);
  }
  // Metade das vezes, a hora pedida está ocupada naquele dia e livre nos vizinhos: é onde o dia trocava calado.
  const l = new Set(livres.get(dia) ?? []);
  if (sorte(2)) l.add(min);
  else for (const k of (l.delete(min), [1, 2, 3])) livres.set(somaDias(dia, k), [...new Set([...(livres.get(somaDias(dia, k)) ?? []), min])].sort((a, b) => a - b));
  livres.set(dia, [...l].sort((a, b) => a - b));
}
async function diz(frase: string): Promise<void> {
  gravou.length = 0;
  conversa.comeca();
  conversa.nova();
  await conversa.manda(frase);
}
const cartao = () => conversa.falas.findLast((f) => f.caso)?.caso;

describe('o dia e a hora ditos são lei', () => {
  beforeEach(() => void vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(`${HOJE}T13:20:00Z`) + 60_000 }));
  it('seiscentas frases contra agendas cheias: o que se grava é sempre o dito', async () => {
    const errou: string[] = [];
    let fez = 0, perguntou = 0;
    for (let i = 0; i < 600; i++) {
      const abre = um(ABRE), [d, dia] = um(DIAS)(), [h, min] = um(HORAS)();
      // Uma em cada quatro se corrige no meio: vale o último dia e a última hora.
      const outra = sorte(4) ? '' : ` ${um(HORAS)()[0]}${um([', não,', ', aliás,', ', digo,', ', ou melhor,'])}`;
      const frase = `${abre} ${d}${outra} ${h}`;
      cheias(dia, min);
      vi.setSystemTime(Date.now() + 20_000);
      await diz(frase);
      const livre = livres.get(dia)!.includes(min), tarefa = abre.startsWith('me lembra');
      for (const g of gravou) if (g.dia !== dia || g.min !== min || g.encaixe || (!livre && !tarefa)) errou.push(`${frase} => gravou ${g.dia} ${hora(g.min)}, e era ${dia} ${hora(min)}${livre ? '' : ', ocupada'}`);
      if (gravou.length > 1) errou.push(`${frase} => gravou ${gravou.length} vezes`);
      if (gravou.length) fez++;
      else {
        perguntou++;
        // Ocupada: nenhuma outra hora vem escolhida, e as opções são daquele dia, se ele tem alguma.
        const q = cartao()?.acha('quando') ?? cartao()?.acha('prazo'), v = q?.v as { dia: string; min: number } | null | undefined;
        if (!q) errou.push(`${frase} => sem cartão: ${JSON.stringify(conversa.falas.at(-1)?.c)}`);
        else if (v && (v.dia !== dia || v.min !== min)) errou.push(`${frase} => propôs ${v.dia} ${hora(v.min)}, e era ${dia} ${hora(min)}`);
        else if (livre && dia !== HOJE && !q.confere && !v) errou.push(`${frase} => estava livre e perguntou: ${q.pede}`);
        else if (!v && !tarefa && livres.get(dia)!.length && !q.opcoes?.every((o) => o.v.startsWith(dia))) errou.push(`${frase} => ofereceu outro dia, e ${dia} tem hora`);
      }
    }
    expect(errou.slice(0, 25)).toEqual([]);
    expect(fez).toBeGreaterThan(150);
    expect(perguntou).toBeGreaterThan(150);
  }, 120_000);

  it.each(['marca a Nair com a Marina às 15h', 'marca a Nair com a Marina na sexta', 'marca a Nair com a Marina sexta à tarde', 'marca a Nair com a Marina semana que vem às 15h', 'marca a Nair com a Marina mês que vem às 9h', 'marca a Nair com a Marina daqui a 10 dias'])('%s: falta dizer uma parte, e nada sai sozinho', async (frase) => {
    livres = new Map(Array.from({ length: 60 }, (_, i) => [somaDias(HOJE, i), [540, 900]]));
    await diz(frase);
    expect(gravou).toEqual([]);
    expect(cartao()).toBeDefined();
  });
  it('dia cheio: diz isso, e não traz outro dia já escolhido', async () => {
    livres = new Map([[somaDias(HOJE, 4), [540]]]);
    for (const f of ['marca a Nair com a Marina amanhã às 9h', 'marca a Nair com a Marina amanhã de manhã', 'marca a Nair com a Marina amanhã', 'marca retorno da Nair com a Marina daqui a 1 dia']) {
      await diz(f);
      expect(gravou, f).toEqual([]);
      expect(cartao()?.acha('quando'), f).toMatchObject({ v: null, opcoes: [{ v: `${somaDias(HOJE, 4)}T540` }, ...(f.endsWith('9h') ? [{ v: `${somaDias(HOJE, 1)}T540Tencaixe` }] : [])] });
    }
  });
});
