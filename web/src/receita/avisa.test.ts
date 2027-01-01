import { expect, it } from 'vitest';
import { aindaValem, cienciaDe, ligaAvisos, tituloDe } from './avisa';

const doItem = { id: 'alergia:1:dipirona', item: 1 };
const daPessoa = { id: 'contada:latex', item: 0, geral: true };

it('o aviso da pessoa não gruda no primeiro remédio nem some por não ter item', () => {
  expect(ligaAvisos([doItem, daPessoa], ['a', 'b']).map((a) => a.chave)).toEqual(['b', '']);
  expect(ligaAvisos([doItem, daPessoa], [])).toEqual([{ ...daPessoa, chave: '' }]);
});
it('mexer nos remédios tira só o aviso do que saiu', () => {
  const l = ligaAvisos([doItem, daPessoa], ['a', 'b']);
  expect(aindaValem(l, ['a']).map((a) => a.id)).toEqual(['contada:latex']);
  expect(aindaValem(l, ['a', 'b'])).toHaveLength(2);
});
it('outro remédio citado no texto é pergunta, no item e na folha inteira', () => {
  for (const geral of [false, true]) {
    const a = { id: 'dentro:dipirona:amoxicilina-500-mg', tipo: 'ritmo', geral };
    expect([tituloDe(a, 'Amoxicilina 500 mg'), cienciaDe(a)]).toEqual(['Tem outro remédio no texto?', 'Conferi: fica no texto']);
  }
});
