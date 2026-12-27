import { describe, expect, it } from 'vitest';
import { MUDA } from '../../ferramentas/site-conteudo.mjs';
import { recepcao } from '../faz/contextos';
import { entende } from '../faz/entende';
import { DURA, nomeDa, perto, roteiro } from './arrasta';

const ocupadas = new Set(MUDA.vizinhos.map(([o]) => o));
const pontos = { fora: { x: 500, y: 400 }, pega: { x: 300, y: 300 }, solta: { x: 400, y: 60 }, palavra: { x: 80, y: 90 } };

describe('a cena de arrastar', () => {
  it('toda frase que a cena escreve é uma que o Assistente entende', () => {
    for (const d of MUDA.dias) for (const h of MUDA.horas) {
      const { passos } = entende(`Muda a Rosa para ${d} às ${h}`, recepcao);
      expect(passos.length === 1 && !passos[0]!.sobrou, `${d} ${h}`).toBe(true);
    }
  });
  it('a consulta nunca pousa em cima de outra', () => {
    for (const o of [MUDA.de, MUDA.mostra, MUDA.para]) expect(ocupadas.has(o), o).toBe(false);
    for (let x = -1; x < 5; x += 0.2) for (let y = -1; y < 6; y += 0.2) expect(ocupadas.has(nomeDa(perto({ x, y }, 4, 5, ocupadas)))).toBe(false);
    expect(perto({ x: 2.5, y: 4.5 }, 4, 5, ocupadas)).toEqual({ d: 2, h: 4 });
  });
  it('o toque na palavra troca só a hora: a causa e o que ela muda se leem juntas', () => {
    expect(MUDA.mostra.split('.')[0]).toBe(MUDA.para.split('.')[0]);
    expect(MUDA.mostra).not.toBe(MUDA.para);
  });
  it('acaba antes de cinco segundos, sem pulo, e o mesmo instante dá o mesmo quadro', () => {
    expect(DURA).toBeLessThan(5);
    let antes = roteiro(0, pontos);
    for (let f = 1; f <= DURA * 60; f += 1) {
      const q = roteiro(f / 60, pontos);
      expect(Math.hypot(q.x - antes.x, q.y - antes.y), `quadro ${f}`).toBeLessThan(24);
      antes = q;
    }
    const a = roteiro(1.4, pontos);
    roteiro(4, pontos);
    expect(roteiro(1.4, pontos)).toEqual(a);
  });
  it('pega e solta no lugar certo, e só leva com o dedo apertado', () => {
    expect(roteiro(0.8, pontos)).toMatchObject({ x: 300, y: 300, aperta: 1, leva: true });
    const fim = roteiro(1.95, pontos);
    expect([fim.x, fim.y].map(Math.round)).toEqual([400, 60]);
    for (let t = 0; t < DURA; t += 0.05) { const q = roteiro(t, pontos); if (q.leva) expect(q.aperta).toBe(1); }
  });
  it('a palavra troca no instante em que o dedo está em cima dela, e quem lê tem tempo entre um gesto e outro', () => {
    const troca = [...Array(Math.round(DURA * 100)).keys()].map((i) => i / 100).find((t) => roteiro(t, pontos).tocou)!;
    const q = roteiro(troca, pontos);
    expect([q.x, q.y].map(Math.round)).toEqual([80, 90]);
    expect(q.aperta).toBeGreaterThan(0.9);
    expect(roteiro(2.75, pontos)).toMatchObject({ x: 400, y: 60, aperta: 0 });
  });
});
