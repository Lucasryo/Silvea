import { describe, expect, it } from 'vitest';
import { dizSenha } from './senhas';

describe('sinal de senha dividida', () => {
  it('diz a conta de um acesso só', () => {
    expect(dizSenha({ acessos: 1, dias: 5, maior: 2 })).toBe('O mesmo acesso apareceu em 2 computadores ao mesmo tempo em 5 dos últimos 30 dias.');
    expect(dizSenha({ acessos: 1, dias: 3, maior: 4 })).toBe('O mesmo acesso apareceu em até 4 computadores ao mesmo tempo em 3 dos últimos 30 dias.');
  });
  it('com mais de um acesso, não junta os computadores de todos', () => {
    expect(dizSenha({ acessos: 2, dias: 7, maior: 2 })).toBe('2 acessos apareceram em mais de um computador ao mesmo tempo em 7 dos últimos 30 dias.');
    expect(dizSenha({ acessos: 3, dias: 7, maior: 3 })).toBe('3 acessos apareceram em mais de um computador ao mesmo tempo em 7 dos últimos 30 dias, um deles em até 3.');
  });
});
