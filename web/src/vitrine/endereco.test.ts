import { describe, expect, it } from 'vitest';
import { enderecoDe } from './endereco';

const de = (t: string): string => enderecoDe(t, 'silvea.com.br');

describe('o endereço da clínica, do jeito que a pessoa escreve', () => {
  it('aceita o endereço, com maiúscula ou espaço sobrando', () => {
    expect(['lumiar', 'Lumiar', ' LUMIAR ', 'horta-viva', 'clinica-lumiar'].map(de)).toEqual(['lumiar', 'lumiar', 'lumiar', 'horta-viva', 'clinica-lumiar']);
  });
  it('aceita o endereço inteiro e o link colado', () => {
    expect(['lumiar.silvea.com.br', 'https://lumiar.silvea.com.br/entrar?x=1#y', 'HTTPS://Lumiar.Silvea.com.br/'].map(de)).toEqual(['lumiar', 'lumiar', 'lumiar']);
    expect(enderecoDe('http://lumiar.localhost:8081/', 'localhost:8081')).toBe('lumiar');
  });
  it('o nome vira o endereço que a abertura sugere', () => {
    expect(['Clínica Lumiar', 'Clínica Horta Viva', 'Dra. Lia Prado Nutrição', 'Clínica'].map(de)).toEqual(['lumiar', 'horta-viva', 'lia-prado-nutricao', 'clinica']);
  });
  it('e-mail e o que não tem letra nem número não viram endereço', () => {
    expect(['bia@clinica.exemplo', '', '  ', '!!', '-'].map(de)).toEqual(['', '', '', '', '']);
  });
});
