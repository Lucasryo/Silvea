import { expect, it } from 'vitest';
import { aindaValem, ligaAvisos } from './avisa';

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
