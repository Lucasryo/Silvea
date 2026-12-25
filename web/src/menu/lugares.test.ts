import { readFileSync } from 'node:fs';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ehDoSistema, ordemDoMenu, SISTEMAS } from '../areas/sistemas';
import { fixas, lugaresDe, MORA, troca, type DoMenu } from './lugares';

/** O menu inteiro de quem pode tudo, na área pedida. */
const D = ['orcamentos', 'servicos', 'pacotes', 'planos', 'convenios', 'caixa', 'extrato', 'notas', 'repasses'];
const G = ['direcao', 'retorno', 'relatorios', 'estoque', 'vigilancia', 'configuracoes'];
function tudo(area: keyof typeof SISTEMAS): DoMenu[] {
  const dia = ordemDoMenu([area]);
  return [
    { raiz: 'hoje', nome: 'Hoje' },
    ...dia.map((raiz) => ({ raiz, nome: raiz, secao: 'Clínica' as const })),
    ...D.filter((r) => !dia.includes(r)).map((raiz) => ({ raiz, nome: raiz, secao: 'Dinheiro' as const })),
    ...G.filter((r) => ehDoSistema(r, [area])).map((raiz) => ({ raiz, nome: raiz, secao: 'Gestão' as const })),
  ];
}
const ids = (l: DoMenu[]): string[] => lugaresDe(l).map((x) => x.id);

describe('os lugares do menu', () => {
  it('em toda profissão cabem em oito, e nenhuma tela some nem se repete', () => {
    for (const a of Object.keys(SISTEMAS) as (keyof typeof SISTEMAS)[]) {
      const l = tudo(a), v = lugaresDe(l);
      expect(v.length, a).toBeLessThanOrEqual(8);
      expect(v.flatMap((x) => x.telas.map((t) => t.raiz)).toSorted(), a).toEqual(l.map((t) => t.raiz).toSorted());
      for (const x of v) expect(x.partes.flatMap((p) => p.l)).toEqual(x.telas);
    }
  });
  it('toda tela do menu tem lugar', () => {
    const l = readFileSync('src/nucleo/telas.ts', 'utf8').split('\n').filter((x) => /^ {2}\{ raiz:/.test(x) && !/dentro:/.test(x));
    expect(l.length).toBeGreaterThan(20);
    for (const x of l) expect(Object.keys(MORA)).toContain(/raiz: '([\w-]+)'/.exec(x)![1]);
  });
  it('começa pelo dia e termina no dinheiro e na gestão', () => {
    expect(ids(tudo('medica'))).toEqual(['hoje', 'agenda', 'atendimento', 'pacientes', 'interno', 'dinheiro', 'gestao']);
    expect(ids(tudo('odonto'))).toEqual(['hoje', 'agenda', 'atendimento', 'pacientes', 'orcamentos', 'interno', 'dinheiro', 'gestao']);
  });
  it('o clique abre a tela que dá nome ao lugar', () => {
    const v = lugaresDe(tudo('veterinaria'));
    expect(v.map((x) => x.telas[0]!.raiz)).toEqual(['hoje', 'agenda', 'atendimento', 'pacientes', 'interno', 'caixa', 'direcao']);
  });
  it('lugar com uma tela só tem o nome dela', () => {
    const v = lugaresDe([{ raiz: 'agenda', nome: 'Agenda' }, { raiz: 'servicos', nome: 'Serviços e preços', secao: 'Dinheiro' }, { raiz: 'relatorios', nome: 'Relatórios', secao: 'Gestão' }]);
    expect(v.map((x) => x.nome)).toEqual(['Agenda', 'Serviços e preços', 'Relatórios']);
  });
  it('sem Atendimento, o que morava nele vai para Pacientes, e sem os dois fica à vista', () => {
    const r: DoMenu = { raiz: 'receita', nome: 'Receitas', secao: 'Clínica' };
    expect(lugaresDe([r, { raiz: 'pacientes', nome: 'Pacientes' }])[0]!.telas.map((t) => t.raiz)).toEqual(['pacientes', 'receita']);
    expect(ids([r])).toEqual(['receita']);
  });
  it('quem só vende vê Dinheiro sem título de parte', () => {
    const v = lugaresDe(['orcamentos', 'servicos'].map((raiz) => ({ raiz, nome: raiz, secao: 'Dinheiro' as const })));
    expect(v[0]!.nome).toBe('Dinheiro');
    expect(v[0]!.partes.map((p) => p.t)).toEqual(['']);
  });
});

describe('fixar no menu', () => {
  const g = new Map<string, string>();
  beforeEach(() => {
    g.clear();
    vi.stubGlobal('localStorage', { getItem: (k: string) => g.get(k) ?? null, setItem: (k: string, v: string) => void g.set(k, v) });
  });
  it('fixa, solta, é de cada pessoa e não passa de quatro', () => {
    expect(troca('a', 'caixa')).toEqual(['caixa']);
    expect(fixas('b')).toEqual([]);
    expect(troca('a', 'caixa')).toEqual([]);
    for (const r of ['1', '2', '3', '4', '5']) troca('a', r);
    expect(fixas('a')).toEqual(['2', '3', '4', '5']);
  });
  it('guardado estragado não derruba o menu', () => {
    g.set('silvea:menu:a', '{');
    expect(fixas('a')).toEqual([]);
    g.set('silvea:menu:a', '[1,"caixa"]');
    expect(fixas('a')).toEqual(['caixa']);
  });
});
