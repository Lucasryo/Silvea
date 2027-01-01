import { describe, expect, it } from 'vitest';
import { faltaNaSenha } from './senha';
import comuns from './senhas-comuns.json';

describe('a senha nova, com os mesmos exemplos do servidor', () => {
  const nomes = ['Dra. Marina Falcão', 'Clínica Lumiar'];
  it.each(comuns.fracas)('recusa %s', (s) => expect(faltaNaSenha(s, '', 'marina@lumiar.exemplo', nomes)).toMatch(/^Fácil/));
  it.each(comuns.fortes)('aceita %s', (s) => expect(faltaNaSenha(s, '', 'marina@lumiar.exemplo', nomes)).toBe(''));
});
