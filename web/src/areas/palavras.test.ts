import { afterEach, describe, expect, it } from 'vitest';
import { naFala, naFolha, pal } from './palavras.svelte';

afterEach(() => void (pal.bicho = false));
describe('palavras da área', () => {
  it('sem a veterinária, tudo lê paciente', () => {
    expect([pal.um, pal.uns, pal.Um, pal.Uns, pal.dono, pal.donos]).toEqual(['paciente', 'pacientes', 'Paciente', 'Pacientes', 'paciente', 'pacientes']);
  });
  it('na veterinária, o animal é atendido e o tutor responde', () => {
    pal.bicho = true;
    expect([`Novo ${pal.um}`, `Quais ${pal.uns}`, `Espera o ${pal.dono}`, `O que os ${pal.donos} acharam`]).toEqual(['Novo animal', 'Quais animais', 'Espera o tutor', 'O que os tutores acharam']);
  });
});
it('onde não há remédio, receita se lê prescrição', () => {
  expect(naFolha('Receita assinada')).toBe('Receita assinada');
  pal.cuidado = true;
  expect([naFolha('Receita assinada'), naFolha('assinou uma receita'), naFolha('Receitas do dia')]).toEqual(['Prescrição assinada', 'assinou uma prescrição', 'Prescrições do dia']);
  pal.cuidado = false;
});
describe('o que o servidor escreve, na fala da profissão', () => {
  afterEach(() => void (pal.ato = 'consulta'));
  it('na médica, nada muda', () => {
    expect(naFala('Pacientes sem retorno desde a última consulta')).toBe('Pacientes sem retorno desde a última consulta');
  });
  it('na veterinária, quem é atendido é o animal e quem responde é o tutor', () => {
    pal.bicho = true;
    expect([naFala('Pacientes novos'), naFala('Paciente'), naFala('criou um link para o celular do paciente', 'dono')]).toEqual(['Animais novos', 'Animal', 'criou um link para o celular do tutor']);
  });
  it('onde se diz sessão, consulta vira sessão', () => {
    pal.ato = 'sessão';
    expect([naFala('Ouvir a consulta'), naFala('Consultas do mês')]).toEqual(['Ouvir a sessão', 'Sessões do mês']);
  });
});
