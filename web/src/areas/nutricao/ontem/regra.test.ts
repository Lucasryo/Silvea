import { expect, it } from 'vitest';
import type { Alimento } from '../tipos';
import { escolhe, naTabela } from './comum';
import { comDito, leDia, leDito, noSingular, serve } from './regra';

const arroz: Alimento = { id: 'a', nome: 'Arroz, tipo 1, cozido', grupo: 'Cereais', fonte: 'TACO', por_100g: {}, medidas: [{ nome: 'colher de sopa', gramas: 25 }], proprio: false };

it('lê um pedaço do jeito que se fala', () => {
  expect(leDito('2 colheres de sopa de arroz')).toEqual({ nome: 'arroz', quanto: 2, medida: 'colher de sopa' });
  expect(leDito('um copo de leite integral')).toEqual({ nome: 'leite integral', quanto: 1, medida: 'copo' });
  expect(leDito('120 g de frango grelhado')).toEqual({ nome: 'frango grelhado', quanto: 120, medida: 'g' });
  expect(leDito('uma xícara e meia de café')).toEqual({ nome: 'café', quanto: 1.5, medida: 'xicara' });
  expect(leDito('duas bananas')).toEqual({ nome: 'bananas', quanto: 2, medida: null });
  expect(leDito('salada')).toEqual({ nome: 'salada', quanto: null, medida: null });
  expect(leDito(' ')).toBeNull();
});
it('separa o dia em refeições', () => {
  const d = leDia('Café: 2 pães com manteiga e café com leite. Almoço às 13h: 4 colheres de arroz, feijão, 1,5 concha de molho\njantar 20:15 sopa');
  expect(d.map((r) => [r.nome, r.hora, r.itens.map((i) => i.nome)])).toEqual([
    ['Café da manhã', '07:30', ['pães com manteiga', 'café com leite']],
    ['Almoço', '13:00', ['arroz', 'feijão', 'molho']],
    ['Jantar', '20:15', ['sopa']],
  ]);
  expect(d[1]!.itens[2]!.quanto).toBe(1.5);
  expect(leDia('café preto')).toEqual([{ nome: 'Refeição', hora: null, itens: [{ nome: 'café preto', quanto: null, medida: null }] }]);
});
it('só diz que está certo quando a medida existe', () => {
  expect(serve(arroz, 'arroz cozido')).toBe(true);
  expect(serve(arroz, 'arroz integral')).toBe(false);
  expect(comDito(arroz, { nome: 'arroz', quanto: 4, medida: 'colher de sopa' })).toMatchObject({ porcao: { gramas: 100, quantidade: 4 }, certo: true });
  expect(comDito(arroz, { nome: 'arroz', quanto: 1, medida: 'escumadeira' }).certo).toBe(false);
  expect(comDito(arroz, { nome: 'arroz', quanto: null, medida: null }).certo).toBe(false);
});
it('acha no singular o que foi dito no plural', () => {
  expect(['pães franceses', 'bananas', 'colheres', 'atuns', 'arroz'].map(noSingular)).toEqual(['pão francês', 'banana', 'colher', 'atum', 'arroz']);
});
it('a palavra de todo dia é a comida do prato, e não o pó nem o cru', () => {
  const a = (nome: string, grupo = 'Carnes e derivados'): Alimento => ({ id: nome, nome, grupo, fonte: 'TACO', por_100g: {}, medidas: [], proprio: false });
  expect(['café', 'leite', 'arroz integral', 'feijão', 'frango grelhado', 'manteiga'].map(naTabela)).toEqual(['Café, infusão 10%', 'Leite, de vaca, integral', 'Arroz, integral, cozido', 'Feijão, carioca, cozido', 'Frango, peito, sem pele, grelhado', 'Manteiga, com sal']);
  const l = [a('Frango, coração, cru'), a('Frango, coração, grelhado'), a('Frango, coxa, sem pele, crua'), a('Frango, coxa, sem pele, cozida')];
  expect(escolhe(l, 'coxa de frango')?.nome).toBe('Frango, coxa, sem pele, cozida');
  expect(escolhe(l, 'coração de frango')?.nome).toBe('Frango, coração, grelhado');
  expect(escolhe([a('Salada, de legumes, com maionese', 'Verduras, hortaliças e derivados')], 'salada')).toBeUndefined();
  expect(escolhe([a('Macarrão, trigo, cru', 'Cereais e derivados')], 'macarrão')).toBeUndefined();
  expect(escolhe([a('Mamão, papaia, cru', 'Frutas e derivados')], 'mamão')?.nome).toBe('Mamão, papaia, cru');
  expect(escolhe([a('Feijão, preto, cozido'), { ...a('Feijão'), proprio: true }], 'feijão')?.proprio).toBe(true);
});
it('o que veio antes do almoço, sem nome, é o café da manhã', () => {
  expect(leDia('Café com leite e um pão francês com manteiga. Almoço arroz e feijão').map((r) => r.nome)).toEqual(['Café da manhã', 'Almoço']);
});
it('manteiga sem medida não entra com 100 g', () => {
  const g = (nome: string) => comDito({ ...arroz, nome, medidas: [] }, { nome, quanto: null, medida: null });
  expect([g('Manteiga, com sal').porcao.gramas, g('Azeite, de oliva, extra virgem').porcao.gramas, g('Mamão, papaia, cru').porcao.gramas]).toEqual([10, 10, 100]);
  expect(g('Manteiga, com sal').certo).toBe(false);
});
