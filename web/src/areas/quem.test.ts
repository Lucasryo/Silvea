import { expect, it } from 'vitest';
import { ehDaMinha } from './quem';
import type { Areas } from './tipos';

const area = (id: string, escolhida: boolean, ...modulos: string[]) => ({ id, nome: id, texto: '', conselho: [], modulos, escolhida });
const mista = (minha: string | null): Areas => ({ itens: [area('psicologia', true, 'nota_sigilosa'), area('estetica', true, 'mapa_aplicacao'), area('nutricao', false, 'nutricao')], minha, mais: [] }) as unknown as Areas;

it('na casa mista, cada um vê a ferramenta da própria área', () => {
  expect(ehDaMinha(mista('psicologia'), 'nota_sigilosa')).toBe(true);
  expect(ehDaMinha(mista('psicologia'), 'mapa_aplicacao')).toBe(false);
});
it('módulo ligado à mão e gente sem área veem tudo', () => {
  expect(ehDaMinha(mista('psicologia'), 'nutricao')).toBe(true);
  expect(ehDaMinha(mista(null), 'mapa_aplicacao')).toBe(true);
  expect(ehDaMinha(null, 'mapa_aplicacao')).toBe(true);
});
