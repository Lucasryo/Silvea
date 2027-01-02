// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import type { Atendimento } from '../nucleo/tipos';
import { porQueNaoAssinou } from './caneta';
import { Ficha } from './ficha.svelte';

afterEach(() => vi.unstubAllGlobals());
const folha = (situacao: string): Atendimento => ({ id: 'a1', situacao, texto: 'Dor de garganta.', marcas: [], exame: {}, versao: 3, profissional: { id: 'marina' }, paciente: { id: 'teresa' } }) as unknown as Atendimento;
const resposta = (status: number, corpo: unknown): Response => new Response(JSON.stringify(corpo), { status });

/** O servidor encerrou e a resposta se perdeu. A pessoa toca de novo, e a janela não pode ficar presa num "já foi encerrado". */
it('encerrar de novo o que já encerrou mostra a consulta encerrada', async () => {
  const f = new Ficha(folha('aberto'));
  vi.stubGlobal('fetch', vi.fn(async (_u: string, i: RequestInit) => (i.method === 'POST' ? resposta(409, { erro: { codigo: 'encerrado', mensagem: 'Este atendimento já foi encerrado.' } }) : resposta(200, folha('encerrado')))));
  expect(await f.encerra('2468')).toBeNull();
  expect(f.dados.situacao).toBe('encerrado');
});
it('outra recusa continua chegando a quem encerra', async () => {
  const f = new Ficha(folha('aberto'));
  vi.stubGlobal('fetch', vi.fn(async () => resposta(422, { erro: { codigo: 'pin', mensagem: 'O PIN não confere.' } })));
  await expect(f.encerra('0000')).rejects.toThrow('O PIN não confere.');
  expect(f.dados.situacao).toBe('aberto');
});
it('a resposta que se perde não pede o PIN outra vez', async () => {
  const f = new Ficha(folha('aberto'));
  let vezes = 0;
  vi.stubGlobal('fetch', vi.fn(async (_u: string, i: RequestInit) => {
    if (i.method !== 'POST') return resposta(200, folha('encerrado'));
    if (++vezes === 1) throw new TypeError('caiu');
    return resposta(409, { erro: { codigo: 'encerrado', mensagem: 'Este atendimento já foi encerrado.' } });
  }));
  await f.encerra('2468');
  expect([f.dados.situacao, vezes]).toEqual(['encerrado', 2]);
});
it('a folha guarda se a evolução saiu com o certificado, ou por que ficou para assinar à mão', async () => {
  for (const [digital, aviso_certificado] of [[true, null], [false, 'certificado_vencido'], [false, null]] as const) {
    const f = new Ficha(folha('aberto'));
    vi.stubGlobal('fetch', vi.fn(async (_u: string, i: RequestInit) => resposta(200, i.method === 'POST' ? { valeu_o_marcado: null, digital, aviso_certificado } : folha('encerrado'))));
    await f.encerra('2468');
    expect(f.caneta).toEqual({ digital, aviso: aviso_certificado });
  }
  for (const a of ['certificado_vencido', 'certificado_travado', 'papel_nao_saiu', 'nuvem_no_papel', 'outro_dia']) expect(porQueNaoAssinou(a)).toContain('imprima e assine');
  expect(porQueNaoAssinou('nuvem_no_papel')).toContain('Você escolheu assinar no papel');
});
