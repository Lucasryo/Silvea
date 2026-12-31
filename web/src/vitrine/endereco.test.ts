import { describe, expect, it } from 'vitest';
import { enderecoDe } from './endereco';
import { escolhida } from './escolha';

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
  it('apóstrofo e hífen separam palavra, como na abertura', () => {
    expect(["Clínica D'Ávila", 'Clínica D’Ávila', "D'Ávila", 'Clínica Bem-Estar', 'Clínica Sol & Mar', 'dr.marcos'].map(de)).toEqual(['d-avila', 'd-avila', 'd-avila', 'bem-estar', 'sol-mar', 'marcos']);
  });
  it('nome comprido para na palavra inteira que passa do limite da abertura', () => {
    expect(de('Clínica Integrada de Reabilitação e Fisioterapia do Vale')).toBe('integrada-de-reabilitacao-e');
    expect(de('Clínica Integrada de Reabilitação Infantil')).toBe('integrada-de-reabilitacao-infantil');
  });
  it('e-mail e o que não tem letra nem número não viram endereço', () => {
    expect(['bia@clinica.exemplo', '', '  ', '!!', '-'].map(de)).toEqual(['', '', '', '', '']);
  });
});

describe('a profissão escolhida no site', () => {
  it('vale a da página, e na falta dela a que veio no link', () => {
    expect([escolhida('odonto', ''), escolhida('odonto', '?area=fono'), escolhida(undefined, '?area=terapia_ocupacional'), escolhida(undefined, '?x=1&area=fono&y=2'), escolhida(undefined, '')]).toEqual(['odonto', 'odonto', 'terapia_ocupacional', 'fono', undefined]);
  });
  it('o que não tem cara de profissão não segue para o endereço da abertura', () => {
    expect(['?area=<b>', '?area=', '?area=a%20b', '?area=fono"x', '?subarea=fono'].map((b) => escolhida(undefined, b))).toEqual([undefined, undefined, undefined, undefined, undefined]);
  });
});
