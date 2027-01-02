import { expect, test } from 'vitest';
import { diz, type AvisoDaConta } from './daConta';

const a = (tipo: string, dados = {}, por: string | null = null): AvisoDaConta => ({ id: '1', tipo, em: '2026-12-21T13:20:00Z', visto: false, dados, por, pessoa: 'Marina' });
const hora = (i: string): string => i.slice(0, 10);

test('o aviso diz quem fez, quando vale e o que fazer', () => {
  expect(diz(a('senha_trocada', {}, 'Sofia Lins'), hora).o_que).toBe('Sofia Lins deu uma senha nova à sua conta.');
  expect(diz(a('senha_trocada'), hora).o_que).toBe('A sua senha foi trocada.');
  expect(diz(a('prova_de_outro', { ate: '2026-12-22T13:20:00Z' }), hora).o_que).toBe('Marina pediu um PIN novo sem o antigo. Vale a partir de 2026-12-22.');
  expect(diz({ ...a('prova_de_outro', { ate: '2026-12-22T13:20:00Z' }), acabou: true }, hora)).toEqual({ o_que: 'Marina pediu um PIN novo sem o antigo.', senao: 'O pedido já não está esperando.' });
  expect(diz(a('novo_registro', { nome: 'Dr. Rui', registro: 'CRM 123 SP' }, 'Sofia Lins'), hora).o_que).toBe('Sofia Lins pôs Dr. Rui para atender, com CRM 123 SP.');
  expect(diz(a('novo_registro', { nome: 'Dr. Rui', registro: 'CRM 123 SP' }, 'Dr. Rui'), hora).o_que).toBe('Dr. Rui já pode atender, com CRM 123 SP.');
});

test('a ficha que muda de conta diz de quem é, com que registro e para onde foi', () => {
  const dados = { nome: 'Dra. Marina', registro: 'CRM 123 SP' };
  expect(diz(a('sua_ficha', dados, 'Sofia Lins'), hora).o_que).toBe('Sofia Lins pôs a sua ficha de quem atende, com CRM 123 SP, na conta de Marina.');
  expect(diz({ ...a('sua_ficha', dados, 'Sofia Lins'), pessoa: null }, hora).o_que).toBe('Sofia Lins tirou a sua ficha de quem atende da sua conta.');
  expect(diz(a('ficha_mudou', { nome: 'Dra. Marina' }, 'Sofia Lins'), hora).o_que).toBe('Sofia Lins pôs a ficha de Dra. Marina na conta de Marina.');
});

test('todo aviso tem saída, mesmo o que esta tela ainda não conhece', () => {
  for (const t of ['senha_trocada', 'aparelho', 'dois_passos', 'um_passo', 'tentativas', 'prova_espera', 'prova_de_outro', 'novo_registro', 'novo_leitor', 'sua_ficha', 'ficha_mudou', 'espera_cancelada', 'do_futuro']) {
    const d = diz(a(t, { ate: '2026-12-22' }), hora);
    expect(d.o_que.length * d.senao.length, t).toBeGreaterThan(0);
    expect(d.o_que + d.senao, t).not.toMatch(/undefined|null|—/);
  }
});
