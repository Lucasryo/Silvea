import { beforeEach, describe, expect, it } from 'vitest';
import * as todos from './contextos';
import { entende, type Contexto } from './entende';
import { costuma, exemplos, lembra, molde } from './moldes';

const TELAS = ['', 'agenda', 'atendimento', 'pacientes', 'receita', 'documentos', 'caixa', 'estoque', 'interno', 'direcao', 'relatorios'];
describe('exemplos', () => {
  it('todo exemplo é entendido por quem o vê, em toda tela', () => {
    const ruins: string[] = [];
    for (const [quem, c] of Object.entries(todos) as [string, Contexto][]) {
      const v = new Set(TELAS.flatMap((t) => [0, 1, 2, 3, 4, 5].flatMap((n) => [...exemplos(c, t, 'Nair Coelho', null, n), ...exemplos(c, t, null, 'Rosa Amaral', n), ...exemplos(c, t, null, null, n)])));
      for (const x of v) {
        const { passos } = entende(x, c);
        if (!passos.length || passos.some((p) => p.sobrou || p.vira)) ruins.push(`${quem}: ${x}`);
      }
    }
    expect(ruins).toEqual([]);
  });
  it('a psicóloga não vê receita nem exame', () => {
    const v = TELAS.flatMap((t) => [0, 1, 2, 3, 4, 5].flatMap((n) => exemplos(todos.psicologa, t, 'Nair', null, n))).join(' ');
    expect(v).not.toMatch(/receita|hemograma/i);
  });
  it('mudam com a tela e com a vez', () => {
    expect(exemplos(todos.dona, 'caixa', null, null, 0)).not.toEqual(exemplos(todos.dona, 'atendimento', 'Nair', null, 0));
    expect(exemplos(todos.dona, 'agenda', null, 'Rosa', 0)).not.toEqual(exemplos(todos.dona, 'agenda', null, 'Rosa', 1));
  });
});
describe('de novo', () => {
  const guarda = new Map<string, string>();
  beforeEach(() => {
    guarda.clear();
    Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: (k: string) => guarda.get(k) ?? null, setItem: (k: string, v: string) => guarda.set(k, v), removeItem: (k: string) => guarda.delete(k) } });
  });
  const de = (f: string, c: Contexto = todos.dona) => entende(f, c).passos.map((p) => molde(p, c)?.frase ?? null);
  it('o molde não leva nome, remédio nem exame', () => {
    expect(de('atestado de 2 dias para a Nair Coelho')).toEqual(['Atestado de 2 dias']);
    expect(de('receita de amoxicilina 500 mg de 8 em 8 horas por 7 dias para a Nair')).toEqual([null]);
    expect(de('pede hemograma e glicemia pra Nair')).toEqual([null]);
    expect(de('avisa a Bia que a Nair está com febre')).toEqual([null]);
    expect(de('bloqueia minha agenda sexta à tarde, vou levar meu filho ao médico')[0]).not.toMatch(/filho|medic/i);
  });
  it('todo molde, com um nome no fim, é entendido do mesmo jeito', () => {
    for (const f of ['atestado de 3 dias pra Rosa', 'declaração de comparecimento para a Rosa', 'repete a última receita da Rosa', 'marca retorno pra Rosa amanhã às 10', 'encaixa a Rosa hoje às 11h', 'marca a Rosa na sexta de manhã', 'bloqueia minha agenda amanhã à tarde', 'vou atrasar 20 min', 'imprime a agenda de amanhã', 'manda mensagem de confirmação pra Rosa']) {
      const a = entende(f, todos.dona).passos[0]!;
      const m = molde(a, todos.dona);
      expect(m, f).toBeTruthy();
      const b = entende(m!.quem ? `${m!.frase} para Caio Bastos` : m!.frase, todos.dona).passos[0];
      expect(b && { faz: b.faz, dia: b.dia?.v, hora: b.hora?.v, turno: b.turno?.v.de, tipo: b.tipo?.v, dias: b.dias?.v, quem: b.quem?.v }, `${f} -> ${m!.frase}`).toEqual({ faz: a.faz, dia: a.dia?.v, hora: a.hora?.v, turno: a.turno?.v.de, tipo: a.tipo?.v, dias: a.dias?.v, quem: m!.quem ? 'Caio Bastos' : undefined });
    }
  });
  it('vira atalho na segunda vez, e cada pessoa tem os seus', () => {
    const m = { frase: 'Atestado de 2 dias', quem: true };
    lembra('a', m);
    expect(costuma('a')).toEqual([]);
    lembra('a', m);
    expect(costuma('a').map((x) => x.frase)).toEqual(['Atestado de 2 dias']);
    expect(costuma('b')).toEqual([]);
  });
});
