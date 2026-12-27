import { describe, expect, it } from 'vitest';
import { ehDoSistema, nomeDaTela, ordemDoMenu, SISTEMAS } from './sistemas';

describe('um sistema por profissão', () => {
  it('cada um começa pelo lugar de escrever e não repete parte nem tela', () => {
    for (const s of Object.values(SISTEMAS)) {
      expect(s.partes[0]!.id).toBe('texto');
      expect(new Set(s.partes.map((p) => p.id)).size).toBe(s.partes.length);
      expect(new Set(s.menu).size).toBe(s.menu.length);
    }
  });
  it('a nutrição não vê ferramenta de médico nem de veterinário', () => {
    for (const r of ['receita', 'vacinas', 'internacao', 'infusao', 'arcada', 'tutores', 'tratamentos']) expect(ehDoSistema(r, ['nutricao'])).toBe(false);
    expect(ehDoSistema('plano', ['nutricao'])).toBe(true);
    expect(ehDoSistema('plano', ['medica'])).toBe(false);
    expect(ehDoSistema('caixa', ['nutricao'])).toBe(true);
  });
  it('quem trabalha sozinha não vê o que é de equipe', () => {
    expect(ordemDoMenu(['nutricao'], 'sozinho')).not.toContain('interno');
    for (const r of ['interno', 'salas', 'repasses', 'equipe']) expect(ehDoSistema(r, ['nutricao'], 'sozinho')).toBe(false);
    expect(ehDoSistema('caixa', ['nutricao'], 'sozinho')).toBe(true);
  });
  it('na casa mista, a recepção vê o comum primeiro e nada repetido', () => {
    const m = ordemDoMenu(['medica', 'nutricao', 'fisioterapia', 'fono']);
    expect(m.slice(0, 3)).toEqual(['agenda', 'atendimento', 'pacientes']);
    expect(m.filter((x) => x === 'tratamentos')).toHaveLength(1);
    expect(m.at(-1)).toBe('interno');
    expect(nomeDaTela('atendimento', ['psicologia', 'fono'])).toBe('Sessões');
    expect(nomeDaTela('atendimento', ['psicologia', 'medica'])).toBeUndefined();
  });
  it('receita de remédio é da médica, da odonto e da veterinária, e a psicologia prescreve cuidado', () => {
    const receitam = Object.values(SISTEMAS).filter((s) => s.receita).map((s) => s.id);
    expect(receitam).toEqual(['medica', 'odonto', 'veterinaria']);
    for (const s of Object.values(SISTEMAS)) {
      expect(ehDoSistema('receita', [s.id])).toBe(Boolean(s.receita));
      expect(ehDoSistema('prescricao', [s.id])).toBe(s.id === 'psicologia');
    }
  });
  it('o estoque aparece onde estiver ligado: quem não usa material começa com ele desligado, no servidor', () => {
    expect(ehDoSistema('estoque', ['nutricao'])).toBe(true);
    expect(ehDoSistema('estoque', ['fono'])).toBe(true);
    expect(ehDoSistema('estoque', ['fono', 'fisioterapia'])).toBe(true);
    expect(ehDoSistema('estoque', ['medica'])).toBe(true);
  });
});
