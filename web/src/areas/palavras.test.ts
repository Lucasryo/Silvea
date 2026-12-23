import { afterEach, describe, expect, it } from 'vitest';
import { pal } from './palavras.svelte';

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
