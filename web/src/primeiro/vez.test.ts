import { describe, expect, it } from 'vitest';
import type { Chegada, Fatos } from './chegada.svelte';
import { sugestao, vez, type Pessoa } from './vez';

const F: Fatos = { marcou: true, encerradas: 0, receitou: false, papel_completo: true, guia_de: null, recebeu_hoje: false, fechou: false, acabou_o_dia: false, equipe: 1, dois_passos: false, pix_do_banco: false, marca_online: false };
const c = (fatos: Partial<Fatos> = {}, mais: Partial<Chegada> = {}): Chegada => ({ com: 'sozinho', recebe: 'particular', vem: 'agora', respondido: true, versao: 1, dia: 1, marco: null, vistos: [], ...mais, fatos: { ...F, ...fatos } });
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
  it('dispensada não volta, e a que trava o dia não se dispensa', () => {
    expect(qual(c({}, { vistos: ['ensaio'] }))).toBeUndefined();
    expect(qual(c({ marcou: false }, { vistos: ['comecar'] }))).toBe('comecar');
  });
  it('a recepção só vê o que é dela', () => {
    expect(vez(c(), BIA)?.d).not.toMatch(/receitar|escrever/);
    expect(qual(c({ marcou: false, encerradas: 1, receitou: true, papel_completo: false }, { dia: 9, com: 'equipe' }), BIA)).toBeUndefined();
    expect(qual(c({ encerradas: 2, recebeu_hoje: true, acabou_o_dia: true }), BIA)).toBe('caixa');
  });
  it('nos marcos, os números e uma ideia só, do que ainda não se usa', () => {
    const m = { dia: 7, pacientes: 3, horarios: 4, consultas: 2, papeis: 1, recebido: 100 };
    expect(vez(c({ encerradas: 2 }, { dia: 7, marco: m }), DONO)?.faz).toEqual({ vai: '/conta?em=fator' });
    expect(sugestao(c({ dois_passos: true }), () => true).vai).toBe('/clinica?em=pix');
    expect(sugestao(c({ dois_passos: true }), () => false).vai, 'não oferece o que o plano não tem').toBe('/relatorios');
    expect(qual(c({ encerradas: 0 }, { dia: 7, marco: { ...m, horarios: 0, consultas: 0 } })), 'sem nada feito não se comemora').toBe('ensaio');
  });
  it('a primeira guia se diz uma vez, no dia em que existir, mesmo num marco', () => {
    const m = { dia: 7, pacientes: 3, horarios: 4, consultas: 2, papeis: 1, recebido: 100 };
    for (const dia of [2, 7, 14, 30]) {
      const x = c({ encerradas: 1, guia_de: 'c1' }, { recebe: 'convenio', dia, marco: dia < 7 ? null : { ...m, dia } });
      expect(vez(x, DONO)).toMatchObject({ id: 'guia', faz: { vai: '/convenios/c1/guias' } });
      expect(vez(x, DONO)?.d, 'nunca promete envio').toMatch(/portal/);
      expect(qual({ ...x, vistos: ['guia'] })).not.toBe('guia');
      expect(qual({ ...x, fatos: { ...x.fatos!, guia_de: null } })).not.toBe('guia');
    }
    expect(qual(c({ encerradas: 1, guia_de: 'c1' }), BIA), 'a recepção também cuida dela').toBe('guia');
  });
  it('antes do pagamento e depois do fim não há cartão', () => {
    expect(vez({ ...c(), dia: null, fatos: null }, DONO)).toBeNull();
  });
});
