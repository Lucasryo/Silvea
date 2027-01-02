import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { resolve, serve, sha256 } from './conta';
import { areaDoEndereco, cartoesDe, faltaNaSenha, focoDe, fotoDe, pinFraco, planoDoEndereco, cabem, cupomDoEndereco, quisDizer, telefoneBonito, type AreaAberta, type CupomAberto } from './dados';
import { depois, quanto, segue } from './preco';

const hex = (v: Uint32Array): string => [...v].map((x) => x.toString(16).padStart(8, '0')).join('');

describe('a conta do aparelho', () => {
  it('é o mesmo SHA-256 do servidor', () => {
    for (const t of ['', 'abc', 'ação e café', 'x'.repeat(55), 'x'.repeat(56), 'x'.repeat(200), '0193f1e2-0000-7000-8000-000000000000:48213'])
      expect(hex(sha256(t))).toBe(createHash('sha256').update(t).digest('hex'));
  });
  it('acha o número, e ele só serve para aquela visita', async () => {
    const n = await resolve('uma visita', 10);
    expect(serve('uma visita', n, 10)).toBe(true);
    expect(serve('uma visita', n, 32)).toBe(false);
  });
});
describe('o que se escreve', () => {
  it('e-mail com uma letra fora do lugar vira pergunta, e endereço que existe não', () => {
    for (const [e, c] of [['ana@gmial.com', 'ana@gmail.com'], ['Ana@gmail.con', 'Ana@gmail.com'], ['a@gmail.com.br', 'a@gmail.com'], ['a@hotmal.com', 'a@hotmail.com'], ['a@outlok.com', 'a@outlook.com'], ['a@yaho.com.br', 'a@yahoo.com.br']] as const)
      expect(quisDizer(e)).toBe(c);
    for (const e of ['a@gmail.com', 'a@ymail.com', 'a@mail.com', 'contato@minhaclinica.com.br', 'a@usp.br', 'a', 'a@', '']) expect(quisDizer(e), e).toBe('');
  });
  it('senha, PIN e telefone', () => {
    expect(faltaNaSenha('curta', 'a@b')).toContain('Mais 5 letras');
    expect(faltaNaSenha('aaaaaaaaaa', 'a@b')).not.toBe('');
    expect(faltaNaSenha('café com pão', 'a@b')).toBe('');
    expect([pinFraco('1234'), pinFraco('0000'), pinFraco('4815'), pinFraco('12')]).toEqual([true, true, false, false]);
    expect(['1', '119', '1190000', '1130000000', '11900000000', '+55 11 90000-0000', '011 90000-0000', '(11) 90000-00001'].map(telefoneBonito)).toEqual(['1', '(11) 9', '(11) 9000-0', '(11) 3000-0000', '(11) 90000-0000', '(11) 90000-0000', '(11) 90000-0000', '(11) 90000-00001']);
  });
  it('toda profissão tem a sua foto, nos dois tamanhos e nos do cartão, e o foco dela', () => {
    for (const a of ['medica', 'odonto', 'nutricao', 'veterinaria', 'psicologia', 'fisioterapia', 'fono', 'terapia_ocupacional', 'estetica', 'podologia', null] as const) {
      expect([fotoDe(a), fotoDe(a, true)].every((f) => /\.avif/.test(f)), String(a)).toBe(true);
      expect(focoDe(a)).toMatch(/^50% \d+%$/);
      if (a) expect(cartoesDe(a)).toMatch(/^([^ ]+-cartao-(\d+)[^ ]*\.avif[^ ]* \2w(,|$)){4}$/);
    }
  });
  it('a profissão escolhida no site só vale se estiver aberta', () => {
    const abertas = [{ id: 'fono', nome: 'Fonoaudiologia', texto: '', conselhos: [] }] satisfies AreaAberta[];
    expect([areaDoEndereco('?area=fono', abertas), areaDoEndereco('?area=medica', abertas), areaDoEndereco('', abertas)]).toEqual(['fono', null, null]);
  });
  it('o plano tocado no site chega escolhido, e só se estiver à venda', () => {
    const planos = [{ id: 'essencial', nome: 'Essencial', ate: 1, preco: 10_000 }, { id: 'rede', nome: 'Rede', ate: 10, preco: 30_000 }, { id: 'combinado', nome: 'Combinado', ate: null, preco: 0 }];
    expect(['?area=fono&plano=rede', '?plano=gratis', ''].map((b) => planoDoEndereco(b, planos))).toEqual(['rede', null, null]);
    expect(planos.map(cabem)).toEqual(['Uma pessoa', 'Até 10 pessoas', 'Pessoas sem limite']);
  });
});
describe('o preço antes de abrir', () => {
  const p = { id: 'clinica', nome: 'Clínica', ate: 3, preco: 20_000 };
  const c: CupomAberto = { codigo: 'VERAO', por_cento: 20, valor: null, meses: 3, precos: { clinica: 16_000 } };
  const liso = (t: string): string => t.replace(/\s/g, ' ');
  it('com cupom diz quanto era, quanto sai e quanto fica depois', () => {
    expect(quanto(p, null)).toEqual({ hoje: 20_000, cheio: null });
    expect(quanto(p, c)).toEqual({ hoje: 16_000, cheio: 20_000 });
    expect(quanto({ ...p, id: 'rede' }, c)).toEqual({ hoje: 20_000, cheio: null });
    expect(quanto({ ...p, preco: 0 }, c)).toBeNull();
    expect(liso(depois(c, 20_000))).toBe('por 3 meses, depois R$ 200 por mês');
    expect(liso(depois({ ...c, meses: 1 }, 20_000))).toBe('no primeiro mês, depois R$ 200 por mês');
  });
  it('quem paga antes de entrar sabe da renovação e da devolução, e quem tem dias grátis sabe que nada é cobrado', () => {
    expect(segue(0)).toMatch(/próximo passo[\s\S]*todo mês[\s\S]*7 dias/);
    expect(segue(14)).toMatch(/^São 14 dias grátis, e nada é cobrado sozinho/);
  });
  it('o cupom do link chega guardado', () => {
    expect(['?plano=rede&cupom=VERAO20', '?plano=rede', ''].map(cupomDoEndereco)).toEqual(['VERAO20', '', '']);
  });
});
