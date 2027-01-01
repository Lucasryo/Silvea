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
});

test('todo aviso tem saída, mesmo o que esta tela ainda não conhece', () => {
  for (const t of ['senha_trocada', 'aparelho', 'dois_passos', 'um_passo', 'tentativas', 'prova_espera', 'prova_de_outro', 'novo_registro', 'novo_leitor', 'do_futuro']) {
    const d = diz(a(t, { ate: '2026-12-22' }), hora);
    expect(d.o_que.length * d.senao.length, t).toBeGreaterThan(0);
    expect(d.o_que + d.senao, t).not.toMatch(/undefined|null|—/);
  }
});
