import { expect, it } from 'vitest';
import { emTexto, mudou, paradasDe, referencia } from './paradas';

const antes = Array.from({ length: 10 }, (_, i) => ({ em: `2026-${String(i + 1).padStart(2, '0')}-10`, valores: { peso: 90 - i } }));
it('fica a primeira e as mais novas, em ordem, com hoje e a meta no fim', () => {
  const l = paradasDe([...antes].reverse(), { peso: 80 }, { peso: 75 }, '2026-12-21');
  expect(l.map((p) => p.curto)).toEqual(['10/01', '10/05', '10/06', '10/07', '10/08', '10/09', '10/10', 'Hoje', 'Meta']);
  expect(l.at(-1)!.v).toEqual({ peso: 75 });
});
it('ficha só com dobras não vira parada, e ano diferente aparece', () => {
  expect(paradasDe([{ em: '2025-06-01', valores: { triceps: 12 } }, { em: '2025-07-01', valores: { cintura: 90 } }], {}, null, '2026-12-21').map((p) => p.curto)).toEqual(['01/07/25', 'Hoje']);
});
it('compara com quem faz sentido', () => {
  const l = paradasDe(antes.slice(0, 2), {}, { peso: 75 }, '2026-12-21');
  expect([0, 1, 2, 3].map((i) => referencia(l, i, null))).toEqual([2, 2, 1, 2]);
  expect(referencia(l, 2, l[0]!.id)).toBe(0);
  expect(referencia(l, 0, l[0]!.id)).toBe(2);
  expect(referencia(paradasDe([], {}, null, '2026-12-21'), 0, null)).toBe(-1);
});
it('diz em palavras o que é medido e o que é estimado', () => {
  expect(emTexto({ id: 'agora', tipo: 'agora', dia: '', quando: 0, nome: 'Hoje', curto: 'Hoje', v: { peso: 78.4, cintura: 94 } })).toBe('Hoje: peso 78,4 kg, cintura 94 cm, quadril estimado pelo desenho, braço estimado pelo desenho, panturrilha estimada pelo desenho.');
  expect([mudou(90, 94), mudou(90, 90), mudou(90, null)]).toEqual(['-4', 'igual', '']);
});
