import { expect, it } from 'vitest';
import type { Alimento } from './tipos';
import { comMedida, comQuanto, comprasEmTexto, dizDiferenca, escreveQuanto, leHora, leQuanto, medidaNo, porcaoDe, porHora, quantoDe, soma, temNele } from './regra';

const a = (id: string, por: Alimento['por_100g'], medidas: Alimento['medidas'] = []): Alimento => ({ id, nome: id, grupo: 'x', fonte: 'teste', por_100g: por, medidas, proprio: false });
const pao = a('pão', { kcal: 300, proteina: 8, carbo: 58 }, [{ nome: 'fatia', gramas: 25 }, { nome: 'unidade média', gramas: 50 }]);
const ovo = a('ovo', { kcal: 146, proteina: 13, carbo: 0, gordura: 9.5 });
const acha = (id: string): Alimento | undefined => [pao, ovo].find((x) => x.id === id);

it('nutriente que faltou não vira zero calado', () => {
  const r = soma([{ alimento_id: 'pão', nome: 'Pão', gramas: 50 }, { alimento_id: 'ovo', nome: 'Ovo', gramas: 50 }], acha);
  expect(r.v['kcal']).toBe(223);
  expect(r.v['gordura']).toBe(4.75);
  expect(r.sem['gordura']).toEqual(['Pão']);
  expect(r.sem['kcal']).toBe(undefined);
});
it('hora da refeição que não dá para ler não vira outra hora', () => {
  expect(['7', '0730', '7:30', '19h', '12h30', '23:59', ''].map(leHora)).toEqual(['07:00', '07:30', '07:30', '19:00', '12:30', '23:59', null]);
  expect(['-50', '50', '24:00', '12:75', 'cedo', '1:2:3'].map(leHora)).toEqual([undefined, undefined, undefined, undefined, undefined, undefined]);
});
it('o alimento que é a própria alergia não se repete', () => {
  expect(temNele('Amendoim, grão, cru', 'Amendoim')).toBe('Amendoim, grão, cru está no plano');
  expect(temNele('Paçoca', 'Amendoim')).toBe('Paçoca tem amendoim');
});
it('lê fração como se escreve na cozinha', () => {
  expect(['2', '1,5', '1/2', '1 1/2', '', '0', 'dois', '3/0'].map(leQuanto)).toEqual([2, 1.5, 0.5, 1.5, null, null, null, null]);
  expect([2, 1.5, 0.5, 0.333, 12.5].map(escreveQuanto)).toEqual(['2', '1 1/2', '1/2', '1/3', '12,5']);
});
it('plural só do que vem antes do de', () => {
  expect([medidaNo(2, 'colher de sopa'), medidaNo(1.5, 'fatia'), medidaNo(3, 'unidade média'), medidaNo(2, 'porção'), medidaNo(2, 'copo (200 ml)')]).toEqual(['colheres de sopa', 'fatia', 'unidades médias', 'porções', 'copos (200 ml)']);
});
it('trocar de medida guarda o peso', () => {
  const p = comQuanto(porcaoDe(pao), pao, 2);
  expect([p.gramas, quantoDe(p)]).toEqual([50, '2 fatias']);
  expect(quantoDe(comMedida(p, pao, 'unidade média'))).toBe('1 unidade média');
  expect(quantoDe(comMedida(p, pao, 'g'))).toBe('50 g');
  expect(comQuanto(comMedida(p, pao, 'g'), pao, 80)).toMatchObject({ gramas: 80, medida: null, quantidade: null });
  expect(porcaoDe(ovo)).toMatchObject({ gramas: 100, medida: null });
});
it('diz só a diferença que se nota', () => {
  expect(dizDiferenca({ proteina: 2.4, carbo: -6, gordura: 0.3, kcal: 0 })).toBe('+2 g de proteína, -6 g de carboidrato');
  expect(dizDiferenca({ proteina: 0.2 })).toBe('quase igual');
});
it('refeição entra no lugar da hora', () => {
  expect(porHora([{ hora: '19:30', n: 1 }, { hora: null, n: 2 }, { hora: '07:00', n: 3 }]).map((x) => x.n)).toEqual([3, 1, 2]);
});
it('a lista de compras cola numa mensagem', () => {
  expect(comprasEmTexto([{ nome: 'Pães', itens: [{ alimento_id: '1', nome: 'Pão', gramas: 1400, medida: null, quantidade: null }] }], 7)).toBe('Compras para 7 dias\n\nPães\n- Pão: 1,4 kg');
});
