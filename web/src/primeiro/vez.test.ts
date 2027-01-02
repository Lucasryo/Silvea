import { describe, expect, it } from 'vitest';
import type { Chegada, Fatos } from './chegada.svelte';
import { sugestao, vez, type Pessoa } from './vez';

const F: Fatos = { marcou: true, encerradas: 0, receitou: false, papel_completo: true, guia_de: null, guia_ha: null, recebeu_hoje: false, fechou: false, acabou_o_dia: false, equipe: 1, dois_passos: false, pix_do_banco: false, marca_online: false };
const c = (fatos: Partial<Fatos> = {}, mais: Partial<Chegada> = {}): Chegada => ({ com: 'sozinho', recebe: 'particular', vem: 'agora', respondido: true, versao: 1, cabem: 3, dia: 1, marco: null, vistos: [], ...mais, fatos: { ...F, ...fatos } });
const DONO: Pessoa = { gerencia: true, balcao: true, assina: true, recebe: true, semPin: false, semRegistro: false, tem: () => true, receita: true };
const BIA: Pessoa = { ...DONO, gerencia: false, assina: false };
const qual = (x: Chegada, p = DONO): string | undefined => vez(x, p)?.id;

describe('a próxima coisa que vale a pena', () => {
  it('é uma só, na ordem do que mais trava, e sai quando acontece', () => {
    expect(qual(c({ marcou: false }), { ...DONO, semPin: true })).toBe('comecar');
    expect(qual(c(), { ...DONO, semPin: true, semRegistro: true })).toBe('pin');
    expect(qual(c(), { ...DONO, semRegistro: true })).toBe('registro');
    expect(qual(c())).toBe('ensaio');
    expect(qual(c({ encerradas: 1, receitou: true, papel_completo: false }))).toBe('papel');
    expect(qual(c({ encerradas: 1, recebeu_hoje: true, acabou_o_dia: true }))).toBe('caixa');
    expect(qual(c({ encerradas: 1, recebeu_hoje: true }))).toBeUndefined();
    expect(qual(c({ encerradas: 3 }, { com: 'secretaria' }))).toBe('equipe');
    expect(qual(c({ encerradas: 3, equipe: 2 }, { com: 'secretaria' }))).toBe('dois_passos');
    expect(qual(c({ encerradas: 3, dois_passos: true }))).toBeUndefined();
  });
  it('o médico convidado começa pelo registro, antes do PIN, e põe ele mesmo', () => {
    const SONIA: Pessoa = { ...DONO, gerencia: false, balcao: false, assina: false, recebe: false, semPin: true, semRegistro: true };
    for (const x of [c(), c({ marcou: false }), c({ guia_de: 'c1', guia_ha: 0 }), c({}, { vistos: ['registro'] })])
      expect(vez(x, SONIA)).toMatchObject({ id: 'registro', botao: 'Pôr o registro', faz: { abre: 'registro' }, fica: true });
    expect(qual(c(), { ...SONIA, semRegistro: false })).toBe('pin');
  });
  it('dispensada não volta, e a que trava o dia não se dispensa', () => {
    expect(qual(c({}, { vistos: ['ensaio'] }))).toBeUndefined();
    expect(qual(c({ marcou: false }, { vistos: ['comecar'] }))).toBe('comecar');
  });
  it('a recepção só vê o que é dela', () => {
    expect(vez(c(), BIA)?.d).not.toMatch(/receitar|escrever/);
    expect(qual(c({ marcou: false, encerradas: 1, receitou: true, papel_completo: false }, { dia: 9, com: 'equipe' }), BIA)).toBeUndefined();
    expect(qual(c({ encerradas: 2, recebeu_hoje: true, acabou_o_dia: true }), BIA)).toBe('caixa');
  });
  const M = { dia: 7, pacientes: 3, horarios: 4, consultas: 2, papeis: 1, recebido: 100 };
  const no = (dia: number, fatos: Partial<Fatos> = {}, mais: Partial<Chegada> = {}): Chegada => c({ encerradas: 2, ...fatos }, { dia, marco: { ...M, dia }, ...mais });
  it('os dias 7, 14 e 30 dizem coisas diferentes, do que ainda não se usa', () => {
    const ditos = [7, 14, 30].map((d) => vez(no(d), DONO)!);
    expect(ditos.map((v) => v.ideia)).toEqual(['dois_passos', 'ideia_pix', 'ideia_relatorios']);
    expect(new Set(ditos.map((v) => v.d)).size).toBe(3);
    expect(sugestao(no(7, { dois_passos: true }), () => true, 7)?.id).toBe('ideia_online');
    expect(sugestao(no(14, { pix_do_banco: true }), () => true, 14)?.id).toBe('caixa');
    expect(sugestao(no(30, {}, { com: 'secretaria' }), () => true, 30)?.id).toBe('equipe');
    expect(sugestao(no(7, { dois_passos: true }), () => false, 7), 'não oferece o que o plano não tem').toBeNull();
    const usa = vez(no(7, { dois_passos: true, marca_online: true }), DONO)!;
    expect([usa.botao, usa.ideia]).toEqual(['', undefined]);
    expect(usa.d).toMatch(/já está ligado/);
    expect(qual(c({ encerradas: 0 }, { dia: 7, marco: { ...M, horarios: 0, consultas: 0 } })), 'sem nada feito não se comemora').toBe('ensaio');
  });
  it('o conselho recusado não volta, nem no marco nem sozinho', () => {
    expect(vez(no(7, {}, { vistos: ['dois_passos'] }), DONO)?.ideia).toBe('ideia_online');
    expect(qual(no(7, {}, { vistos: ['marco_7', 'dois_passos'] }))).toBeUndefined();
    expect(vez(no(14, {}, { vistos: ['ideia_pix', 'caixa'] }), DONO)?.botao).toBe('');
  });
  it('quem só atende por convênio não ouve de Pix nem de caixa', () => {
    expect(vez(no(14, {}, { recebe: 'convenio' }), DONO)?.ideia).toBeUndefined();
    expect(vez(no(14, { guia_de: 'c1', guia_ha: 9 }, { recebe: 'convenio' }), DONO)).toMatchObject({ id: 'marco_14', ideia: 'guia' });
  });
  it('a primeira guia vem na frente enquanto é nova, e a ignorada não tapa o resto', () => {
    const g = (ha: number, mais: Partial<Fatos> = {}): Partial<Fatos> => ({ encerradas: 1, guia_de: 'c1', guia_ha: ha, ...mais });
    const nova = vez(no(7, g(0), { recebe: 'convenio' }), DONO)!;
    expect(nova).toMatchObject({ id: 'guia', faz: { vai: '/convenios/c1/guias' } });
    expect(nova.d, 'nunca promete envio').toMatch(/portal/);
    for (const dia of [7, 14, 30]) expect(qual(no(dia, g(5), { recebe: 'convenio' }))).toBe(`marco_${dia}`);
    expect(qual(c(g(5, { receitou: true, papel_completo: false }), { dia: 5 }))).toBe('papel');
    expect(qual(c(g(5, { dois_passos: true }), { dia: 5 })), 'e continua lá, no fim').toBe('guia');
    expect(qual(c(g(0), { vistos: ['guia'] }))).not.toBe('guia');
    expect(qual(c(g(0)), BIA), 'a recepção também cuida dela').toBe('guia');
  });
  it('antes do pagamento e depois do fim não há cartão', () => {
    expect(vez({ ...c(), dia: null, fatos: null }, DONO)).toBeNull();
  });
});
