import { expect, test } from 'vitest';
import { SISTEMAS } from '../areas/sistemas';
import { modelosDe } from './modelos';
import { frasesDe } from './prontas';

test('cada profissão tem os seus modelos e as suas frases, e nenhum é o de outra', () => {
  const visto = new Map<string, string>();
  for (const s of Object.values(SISTEMAS)) {
    expect(modelosDe(s.id).length, s.id).toBeGreaterThan(1);
    expect(frasesDe(s.id).length, s.id).toBeGreaterThan(1);
    for (const m of modelosDe(s.id)) {
      expect(visto.get(m.texto), `${s.id}: ${m.nome}`).toBeUndefined();
      visto.set(m.texto, s.id);
      expect(m.texto, m.nome).toContain('___');
    }
  }
});
test('quem não receita remédio nem examina corpo de gente não recebe texto do médico', () => {
  for (const s of Object.values(SISTEMAS)) {
    if (s.id === 'medica') continue;
    const tudo = [...modelosDe(s.id).flatMap((m) => [m.nome, m.texto]), ...frasesDe(s.id).map((f) => f.texto)].join(' ');
    expect(tudo, s.id).not.toMatch(/corad|resfriado|gripe|pressão alta/i);
    if (!s.receita) expect(tudo, s.id).not.toMatch(/remédio/i);
    if (s.ato === 'sessão') expect(tudo, s.id).not.toMatch(/consulta/i);
  }
});
