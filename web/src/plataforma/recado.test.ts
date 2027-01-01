import { expect, it } from 'vitest';
import type { Implantacao } from './empresa';
import { mensagemDe, paradaDe, respostasDe } from './recado';

const x = (d: object): Implantacao['itens'][number] => ({ responsavel: 'Lia Prado', dentro: { com: 'sozinho', recebe: 'particular', vem: 'agora', onde: 'precos', falta: 'os preços', aberta: true, parada_dias: 4, ...d } }) as unknown as Implantacao['itens'][number];
it('o painel diz onde a clínica parou, e a mensagem fala desse passo', () => {
  expect(respostasDe(x({}))).toBe('Trabalha só, particular, começando agora');
  expect(paradaDe(x({}))).toBe('Faltam os preços, parada há 4 dias');
  expect(paradaDe(x({ parada_dias: 0 }))).toBe('Faltam os preços');
  expect(mensagemDe(x({}), 'Sofia Lins')).toMatch(/^Oi, Lia! Aqui é Sofia, da Silvea\. .*quanto custa/);
  expect(mensagemDe(x({}), 'Equipe Silvea')).toMatch(/^Oi, Lia! Aqui é da Silvea\. /);
  expect(mensagemDe(x({ onde: 'pronto' }), 'Sofia Lins')).toContain('primeiros dias');
});
