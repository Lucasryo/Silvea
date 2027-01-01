// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { agenda } from '../agenda/estado.svelte';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Clinica, Compromisso, Eu } from '../nucleo/tipos';
import Antes from './Antes.svelte';

/** O cartão de quem espera lê o prontuário. O dia da clínica anda o tempo todo, e só o que pode ter mudado para esta pessoa se lê de novo. */
type Ouvinte = (e: { data: string }) => void;
let fio: Map<string, Ouvinte>;
let janela: Record<string, unknown> | undefined;
let pedidos: string[];
let alergias: { itens: { id: string; substancia: string }[]; perguntada?: { em: string; por: string } } | null;
let consultas: string[];
let segura: Promise<void> | undefined;

const comp = (id: string, paciente: string, versao: number, mais: Partial<Compromisso> = {}): Compromisso =>
  ({ id, inicio: `${sessao.hoje}T13:00:00Z`, fim: `${sessao.hoje}T13:30:00Z`, situacao: 'marcado', profissional_id: 'eu', tipo_id: 't', sala_id: null, paciente: { id: paciente, nome: paciente }, versao, ...mais }) as unknown as Compromisso;
const avisa = (tipo: string, dado: unknown = {}): void => fio.get(tipo)!({ data: JSON.stringify(dado) });
/** Passa a espera que junta os avisos e deixa as respostas chegarem. */
async function anda(): Promise<void> {
  flushSync();
  await vi.advanceTimersByTimeAsync(1000);
  flushSync();
}
const lidos = (): string[] => pedidos.splice(0).sort();
const texto = (): string => document.body.textContent ?? '';

beforeEach(async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  [fio, pedidos, alergias, consultas, segura] = [new Map(), [], { itens: [] }, ['a1'], undefined];
  vi.stubGlobal('EventSource', class { onopen = null; onerror = null; addEventListener(t: string, f: Ouvinte): void { fio.set(t, f); } close(): void {} });
  vi.stubGlobal('fetch', async (alvo: string) => {
    const u = String(alvo).replace(/^.*\/api\/v1/, '');
    pedidos.push(u);
    const diz = (v: unknown): Response => new Response(JSON.stringify(v), { status: 200 });
    if (u.endsWith('/alergias')) {
      const a = alergias;
      if (segura) await segura;
      return a ? diz(a) : new Response('{}', { status: 500 });
    }
    if (u.includes('/linha')) return diz({ itens: consultas.map((id) => ({ id, tipo: 'atendimento', situacao: 'encerrado', quando: '2026-12-01T12:00:00Z' })), cursor: null });
    if (u.startsWith('/atendimentos/')) return diz({ id: u.split('/')[2], texto: `Consulta ${u.split('/')[2]}`, comecou_em: '2026-12-01T12:00:00Z', profissional: { id: 'd', nome: 'Dr. Davi' } });
    return diz({ respostas: null, enviada_em: null });
  });
  sessao.clinica = { id: 'lumiar', fuso: 'America/Sao_Paulo' } as unknown as Clinica;
  sessao.eu = { usuario: { id: 'u', profissional_id: 'eu' }, permissoes: ['VerAgenda', 'VerProntuario'], modulos: [], areas: ['medica'], area: 'medica' } as unknown as Eu;
  agenda.comps.clear();
  aoVivo.liga();
  // O que a agenda faz ao ligar, sem as leituras dela.
  aoVivo.ouve('compromisso', (d) => agenda.aplica(d as Compromisso));
  agenda.comps.set('h1', comp('h1', 'nair', 1, { situacao: 'chegou' }));
  janela = mount(Antes, { target: document.body, props: { meu: 'eu' } });
  await anda();
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  aoVivo.desliga();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
});

const CONFERE = ['/pacientes/nair/alergias', '/preconsultas/h1'];
const TUDO = ['/atendimentos/a1', ...CONFERE, '/pacientes/nair/linha'].sort();

it('o dia anda para os outros: o cartão fica no lugar, confere alergia e respostas e não relê o histórico', async () => {
  expect(lidos()).toEqual(TUDO);
  expect(texto()).toContain('Ninguém perguntou de alergia');
  const cartao = document.querySelector('section');
  for (let i = 1; i <= 10; i++) {
    avisa('compromisso', comp('h2', 'raul', i));
    flushSync();
    expect(document.querySelector('section')).toBe(cartao);
    await anda();
    expect(lidos()).toEqual(CONFERE);
  }
  // Dez de uma vez, como numa série marcada, são uma conferência só.
  for (let i = 11; i <= 20; i++) avisa('compromisso', comp('h2', 'raul', i));
  await anda();
  expect(lidos()).toEqual(CONFERE);
});

it('alergia registrada em outro aparelho aparece no passo seguinte do dia', async () => {
  alergias = { itens: [{ id: 'x', substancia: 'Penicilina' }] };
  avisa('compromisso', comp('h2', 'raul', 1));
  await anda();
  expect(texto()).toContain('Penicilina');
});

it('o que mexe com esta pessoa relê o histórico, e a consulta nova entra no lugar da velha', async () => {
  lidos();
  avisa('compromisso', comp('h0', 'nair', 1, { profissional_id: 'outro' }));
  await anda();
  expect(lidos()).toEqual([...CONFERE, '/pacientes/nair/linha'].sort());
  consultas = ['a2', 'a1'];
  avisa('atendimento', { id: 'a2', versao: 2 });
  await anda();
  expect(lidos()).toEqual(['/atendimentos/a2', ...CONFERE, '/pacientes/nair/linha'].sort());
  expect(texto()).toContain('Consulta a2');
  avisa('recarregue');
  await anda();
  expect(lidos()).toContain('/pacientes/nair/linha');
});

it('quem negou e quem ninguém perguntou são duas coisas: o cartão diz qual', async () => {
  expect(texto()).toContain('Ninguém perguntou de alergia');
  expect(texto()).not.toContain('Nega alergia');
  alergias = { itens: [], perguntada: { em: '2026-12-01T12:00:00Z', por: 'Marina' } };
  avisa('compromisso', comp('h2', 'raul', 1));
  await anda();
  expect(texto()).toContain('Nega alergia');
  expect(texto()).toMatch(/Perguntado .+ por Marina/);
  expect(texto()).not.toContain('Ninguém perguntou');
});

it('sem conseguir conferir, não diz que não há alergia, e a que já se sabia continua', async () => {
  alergias = null;
  avisa('compromisso', comp('h2', 'raul', 1));
  await anda();
  expect(texto()).toContain('Não deu para ver');
  expect(texto()).not.toContain('Ninguém perguntou de alergia');
  alergias = { itens: [{ id: 'x', substancia: 'Penicilina' }] };
  avisa('recarregue');
  await anda();
  alergias = null;
  avisa('recarregue');
  await anda();
  expect(texto()).toContain('Penicilina');
  expect(texto()).toContain('Uma parte não chegou');
});

it('resposta atrasada de quem já entrou não aparece no cartão de quem vem depois', async () => {
  let solta = (): void => {};
  segura = new Promise((r) => (solta = r));
  alergias = { itens: [{ id: 'x', substancia: 'Penicilina' }] };
  avisa('compromisso', comp('h2', 'raul', 1));
  await anda();
  [segura, alergias] = [undefined, { itens: [] }];
  avisa('compromisso', comp('h1', 'nair', 2, { situacao: 'atendimento' }));
  avisa('compromisso', comp('h2', 'raul', 2, { situacao: 'chegou' }));
  await anda();
  solta();
  await anda();
  expect(texto()).toContain('Antes de raul entrar');
  expect(texto()).toContain('Ninguém perguntou de alergia');
  expect(texto()).not.toContain('Penicilina');
});
