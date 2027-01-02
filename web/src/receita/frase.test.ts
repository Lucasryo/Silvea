import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { deNovo, fraseDe, itemDe, limpo, mesmaFrase, momentos, noPapel } from './frase';

const losartana = { id: 'a', nome: 'Losartana 50 mg', unidade: 'comprimido' };
const TEXTO = 'Se a pressão passar de 16/10, 1 comprimido de manhã; não repetir no mesmo dia';

it('o que a pessoa escreveu vai ao papel letra por letra, e nenhum campo nasce na tela', () => {
  const i = itemDe(losartana, TEXTO, `Receito losartana. ${TEXTO}`);
  expect(i).toMatchObject({ jeito: 'texto', instrucao: TEXTO, dose: null, vezes: null, dias: null, quantidade: null });
  expect(fraseDe({ ...i, no_papel: 'outra coisa' })).toBe(TEXTO);
  expect(itemDe(losartana)).toMatchObject({ jeito: 'campos', instrucao: '' });
});
it('nos campos, a frase é a que o servidor montou, e a observação vai em linha própria', () => {
  const i = { ...itemDe(losartana), instrucao: 'em jejum' };
  expect(noPapel(i)).toEqual({ frase: '', nota: 'em jejum' });
  expect(noPapel({ ...i, no_papel: 'Tomar 1 comprimido uma vez por dia.' })).toEqual({ frase: 'Tomar 1 comprimido uma vez por dia.', nota: 'em jejum' });
});
it('repetir leva a frase que o papel levou, e não fica preso à consulta de antes', () => {
  const antiga = { medicamento_id: 'a', nome: 'X', unidade: 'comprimido', instrucao: 'de manhã', dose: 1, vezes: 1, dias: 30, quantidade: 30, se_precisar: false, continuo: false, no_papel: 'Tomar 1 comprimido de manhã por 30 dias.' };
  expect(deNovo(antiga)).toMatchObject({ jeito: 'texto', instrucao: antiga.no_papel, dose: null, quantidade: 30 });
  const nova = deNovo(itemDe(losartana, TEXTO, 'trecho'));
  expect([nova.instrucao, nova.trecho]).toEqual([TEXTO, undefined]);
  expect(limpo({ ...nova, no_papel: 'x' })).not.toHaveProperty('no_papel');
});
it('mudar a frase em volta não é mudar o remédio; mudar um número é', () => {
  const i = { ...itemDe(losartana, '1 comprimido de manhã'), nome: 'Losartana 50 mg' };
  const a = (nome: string, como: string) => mesmaFrase(i, { nome, como, trecho: '' });
  expect([a('losartana 50 mg', '1 comprimido de manhã.'), a('losartana 100 mg', '1 comprimido de manhã'), a('losartana 50 mg', '2 comprimidos de manhã')]).toEqual([true, false, false]);
});
it('a folha da pessoa leva a frase inteira, também em dias certos', () => {
  const { certos_dias } = JSON.parse(readFileSync(new URL('../../../servidor/crates/clinico/tests/ritmo.json', import.meta.url), 'utf8')) as { certos_dias: string[] };
  for (const f of certos_dias) expect(fraseDe(itemDe(losartana, f))).toBe(f);
  expect(momentos(itemDe(losartana, '1 comprimido de manhã'))).toEqual([0]);
  expect(momentos(itemDe(losartana, '1 comprimido de 8 em 8 horas'))).toEqual([5]);
  expect(momentos(itemDe(losartana, '1 comprimido se tiver dor'))).toEqual([6]);
});
