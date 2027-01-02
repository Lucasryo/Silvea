import { expect, it } from 'vitest';
import { aindaValem, cienciaDe, digita, doisDitos, ligaAvisos, seReescreve, tituloDe } from './avisa';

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
it('ritmo impossível, texto que não bate e dois no nome têm título e resposta próprios', () => {
  const t = (id: string, trava = false) => { const a = { id, tipo: 'ritmo', trava }; return [tituloDe(a, 'Dipirona'), cienciaDe(a)]; };
  expect(tituloDe({ id: 'dose:x', tipo: 'ritmo', trava: true })).toBe('Este ritmo não parece possível');
  expect(t('nao_bate:x')).toEqual(['A observação diz uma coisa, e a frase diz outra', 'Conferi: sai como está']);
  expect(t('dois_no_nome:x')).toEqual(['São dois remédios?', 'É um produto só']);
  expect(t('total:x')).toEqual(['A conta não fecha', 'Conferi: sai como está']);
  expect(t('semanal:x', true)[0]).toBe('Este remédio não é de todo dia');
  expect(['dose:x', 'semanal:x', 'potassio:x', 'maximo:x', 'alergia:1:x'].map((id) => seReescreve({ id, trava: true }))).toEqual([true, true, true, true, false]);
});
it('na veia, a falta do limite e a ampola sem unidade não se chamam dose alta', () => {
  expect(['maximo:0:sem_limite', 'maximo:0:ampolas', 'maximo:0'].map((id) => tituloDe({ id }))).toEqual(['Sem limite conferido', 'Quanto vem na ampola?', 'Dose acima da bula']);
});
it('a dose improvável se confirma digitando de novo o número que está na receita', () => {
  const i = { dose: 40, vezes: 2, quantidade: 400, unidade: 'comprimido' }, a = (texto: string, trava = false) => digita({ id: 'dose:x', texto, trava }, i);
  expect(a('está escrito 40 comprimidos por vez.')).toEqual([{ pergunta: 'Quantos comprimidos por vez?', certo: 40 }]);
  expect(a('está escrito 40 comprimidos por vez, 400 comprimidos para 5 dias.').map((x) => x.certo)).toEqual([40, 400]);
  expect(a('está escrito “de 3 em 1 horas”.', true)).toEqual([]);
  expect(digita({ id: 'nome:x', texto: '', trava: false }, i)).toEqual([]);
});
it('a recusa do servidor diz quais são os dois remédios do nome', () => {
  expect(doisDitos('Item 1: há dois remédios no nome, Dipirona 500 mg e amoxacilina 500 mg. Ponha cada um num item. Se é uma fórmula só, comece o nome por Fórmula.')).toEqual({ um: 'Dipirona 500 mg', outro: 'amoxacilina 500 mg' });
  expect(doisDitos('Item 2: amoxicilina 500 mg está no jeito de tomar de Paracetamol.')).toBeNull();
});
