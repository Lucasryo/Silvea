import { describe, expect, it } from 'vitest';
import { leRegistro } from './registro';

/** O que sai no papel, ou a pergunta que a tela faz. Nunca um número diferente do que a pessoa escreveu. */
const le = (t: string): string => {
  const r = leRegistro(t, 'CRM');
  return r.pede ? '?' : `${r.conselho} ${r.numero} ${r.uf}`;
};

/** Os vinte jeitos de quem revisou, e os que médico escreve no carimbo, no receituário e na assinatura do e-mail. */
const JEITOS: [string, string][] = [
  ['CRM 52-98765-4 RJ', 'CRM 52-98765-4 RJ'],
  ['CRM 52 98765-4 RJ', 'CRM 52-98765-4 RJ'],
  ['CRM-RJ 52.98765-4', 'CRM 52.98765-4 RJ'],
  ['CRM RJ 52987654', 'CRM 52987654 RJ'],
  ['CRMRJ 52987654', 'CRM 52987654 RJ'],
  ['CRM/SP 123456', 'CRM 123456 SP'],
  ['CRM-SP 123.456', 'CRM 123.456 SP'],
  ['CRM SP nº 123456', 'CRM 123456 SP'],
  ['CRM MG 1234-P', 'CRM 1234-P MG'],
  ['CRM 98 765 SP', 'CRM 98765 SP'],
  ['CRM: 45678/PR', 'CRM 45678 PR'],
  ['CRMMG 45678', 'CRM 45678 MG'],
  ['CREMERJ 52-98765-4', 'CRM 52-98765-4 RJ'],
  ['CRM 45678 São Paulo', 'CRM 45678 SP'],
  ['CRM 45678 SP RQE 1234', 'CRM 45678 SP'],
  ['CRM SP 45678 e RQE 1234', 'CRM 45678 SP'],
  ['CRO-RJ-CD 12345', 'CRO CD-12345 RJ'],
  ['crm sp123456', 'CRM 123456 SP'],
  ['CRM 52-0107732-5 RJ', 'CRM 52-0107732-5 RJ'],
  ['CRM 52 0107732-5 RJ', 'CRM 52-0107732-5 RJ'],
  ['CRM-DF 9876-D', 'CRM 9876-D DF'],
  ['CRM 12345 SP / CRM 9988 RJ', '?'],
  // Os nossos.
  ['CRM-RJ 52', '?'],
  ['CRM 52 RJ', '?'],
  ['CRM-RJ 52.12345-6', 'CRM 52.12345-6 RJ'],
  ['CRM 52–98765–4 / RJ', 'CRM 52-98765-4 RJ'],
  ['52-98765-4 RJ', 'CRM 52-98765-4 RJ'],
  ['CRM 1234P MG', 'CRM 1234P MG'],
  ['CRM 1234 P MG', 'CRM 1234-P MG'],
  ['CRM 1234-P/MG', 'CRM 1234-P MG'],
  ['CRM 12345-SP', 'CRM 12345 SP'],
  ['CRM provisório 1234 BA', '?'],
  ['CREMESP 123456', 'CRM 123456 SP'],
  ['CREMEB 12.345', 'CRM 12.345 BA'],
  ['CRM 123456', '?'],
  ['CRM SP', '?'],
  ['CRM 123456 SP RJ', '?'],
  ['CRM 123456789 SP', '?'],
  ['CRM 000000 SP', '?'],
  ['CRM n.º 012345 - Rio Grande do Sul', 'CRM 012345 RS'],
  ['Dra. Marina, CRM 123456 SP', '?'],
  ['CRM-PA 1234 T', 'CRM 1234-T PA'],
  ['CRM123456SP', 'CRM 123456 SP'],
  ['CRM 12 SP 345', '?'],
  ['CRM-SP: 123456 (RQE 45.678)', 'CRM 123456 SP'],
  ['RQE 1234 CRM 45678 SP', 'CRM 45678 SP'],
  ['COREN-SP 112233-ENF', 'COREN 112233-ENF SP'],
  ['COREN 112233 TE SP', 'COREN 112233-TE SP'],
  ['CRP 06/12345 SP', 'CRP 06/12345 SP'],
  ['CREFITO-3 12345-F SP', 'CREFITO 3-12345-F SP'],
  // O traço em todo lugar, o número colado no "nº", e mais de uma especialidade.
  ['CRM-PE-21345', 'CRM 21345 PE'],
  ['CRM/PE/21345', 'CRM 21345 PE'],
  ['CRM.PE.21.345', 'CRM 21.345 PE'],
  ['CRM-21345-PE', 'CRM 21345 PE'],
  ['crm_pe_21345', 'CRM 21345 PE'],
  ['CRM - PE - 21345', 'CRM 21345 PE'],
  ['PE-21345', 'CRM 21345 PE'],
  ['CRM PE N21345', 'CRM 21345 PE'],
  ['CRM PE N.21345', 'CRM 21345 PE'],
  ['CRM/PE sob o nº 21345', 'CRM 21345 PE'],
  ['CRM-PE 21345 RQE 1122 e 3344', 'CRM 21345 PE'],
  ['RQE 1122, CRM-PE 21345', 'CRM 21345 PE'],
  ['CRM-PE-21345-P', 'CRM 21345-P PE'],
  ['CRM-RJ-52-98765-4', 'CRM 52-98765-4 RJ'],
  ['Conselho Regional de Medicina de Pernambuco, 21345', 'CRM 21345 PE'],
  ['COREN-SP-112233-ENF', 'COREN 112233-ENF SP'],
  // A letra O no lugar do zero: ninguém troca por conta própria, a tela pergunta.
  ['CRM 12O456 SP', '?'],
  ['CRM SP 12345O', '?'],
  ['CRM SP O12345', '?'],
  ['CRM-PE-2I345', '?'],
];

describe('o registro sai como a pessoa escreveu, ou a tela pergunta', () => {
  it.each(JEITOS)('%s', (t, certo) => expect(le(t)).toBe(certo));
  it.each('AC AL AM AP BA CE DF ES GO MA MG MS MT PA PB PE PI PR RN RO RR RS SC SE SP TO'.split(' '))('em %s, antes, depois e colado', (uf) => {
    for (const t of [`CRM 1234 ${uf}`, `CRM-${uf} 1234`, `CRM${uf} 1234`, `CRM 1234/${uf}`, `1234 ${uf}`]) expect(le(t), t).toBe(`CRM 1234 ${uf}`);
    expect(le(`CRM ${uf} 1234-P`)).toBe(`CRM 1234-P ${uf}`);
    expect(le(`CRM 1234-D ${uf}`)).toBe(`CRM 1234-D ${uf}`);
  });
  it('a pergunta diz o que falta', () => {
    expect(leRegistro('CRM 123456').pede).toContain('estado');
    for (const t of ['CRM 12O456 SP', 'CRM SP 12345O', 'CRM O12345 SP']) expect(leRegistro(t).pede, t).toContain('Se for zero, escreva 0');
    expect(leRegistro('CRM-RJ 52').pede).toContain('52-12345-6');
    expect(leRegistro('CRM 1 SP / CRM 2 RJ').pede).toContain('um registro só');
  });
});
