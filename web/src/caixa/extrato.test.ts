import { expect, test } from 'vitest';
import { centavos, comeca, doBanco, leOfx, livres, manda, resolvida, type Par } from './extrato';

const OFX = `OFXHEADER:100
<OFX><BANKTRANLIST><STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20261221120000[-3:BRT]<TRNAMT>400.00<FITID>N1<MEMO>PIX RECEBIDO NAIR COELHO
</STMTTRN><STMTTRN><TRNTYPE>DEBIT</TRNTYPE><DTPOSTED>20261221</DTPOSTED><TRNAMT>-1.250,50</TRNAMT><FITID>N1</FITID><MEMO>TARIFA</MEMO></STMTTRN>
<STMTTRN><DTPOSTED>20261221<TRNAMT>400.00<FITID>N1<MEMO>PIX RECEBIDO NAIR COELHO</STMTTRN><STMTTRN><DTPOSTED>torto<TRNAMT>1</STMTTRN></BANKTRANLIST></OFX>`;
test('lê o arquivo do banco, novo ou antigo, sem repetir marca', () => {
  const v = leOfx(OFX);
  expect(v.map((l) => [l.dia, l.valor, l.texto])).toEqual([['2026-12-21', 40_000, 'PIX RECEBIDO NAIR COELHO'], ['2026-12-21', -125_050, 'TARIFA'], ['2026-12-21', 40_000, 'PIX RECEBIDO NAIR COELHO']]);
  expect(new Set(v.map((l) => l.id)).size).toBe(3);
  expect(leOfx('dia;valor')).toEqual([]);
});
test('todo jeito de escrever valor dá o mesmo centavo', () => {
  expect(['1234.56', '1.234,56', '-35,5', '+10', '1.234', 'x', '12'].map(centavos)).toEqual([123_456, 123_456, -3_550, 1_000, 123_400, 0, 1_200]);
});
test('só vai o que a pessoa resolveu', () => {
  const l = leOfx(OFX)[0]!;
  const conta = { id: 'c', nome: 'Nair', descricao: 'Consulta', vence_em: '2026-12-21', versao: 2 };
  const par = (jeito: Par['jeito'], opcoes = [conta]): Par => ({ id: l.id, jeito, porque: '', forma: 'pix', opcoes });
  const [certo, duvida, sem, ja] = [comeca(l, par('certo')), comeca(l, par('duvida')), comeca(l, par('sem', [])), comeca(l, par('ja', []))];
  expect([certo, duvida, sem, ja].map(resolvida)).toEqual([true, false, false, false]);
  expect(livres(duvida, [certo, duvida])).toEqual([]);
  expect(manda(certo, () => 'n')).toMatchObject({ lancamento_id: 'c', versao: 2, forma: 'pix' });
  expect(manda({ ...sem, sim: true, novo: ' Aluguel da sala ' }, () => 'n')).toMatchObject({ novo: { id: 'n', descricao: 'Aluguel da sala' } });
  expect(doBanco('PIX RECEBIDO  12345678900 NAIR COELHO')).toBe('Pix Recebido Nair Coelho');
});
