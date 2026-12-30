import { expect, test } from 'vitest';
import tela from './Entrar.svelte?raw';

// O teclado segue a ordem em que as peças são escritas: entre o e-mail e a senha não pode haver outro lugar para parar.
test('do e-mail, o Tab cai na senha, e Esqueci a senha vem logo depois dela', () => {
  const [email, senha, ajuda, entra] = ['bind:this={campoEmail}', 'bind:this={campoSenha}', 'Esqueci a senha</button>', '<button class="bt tinta todo sobe"'].map((x) => tela.indexOf(x)) as [number, number, number, number];
  expect(email).toBeGreaterThan(0);
  expect(tela.slice(email, senha)).not.toContain('<button');
  expect(senha).toBeLessThan(ajuda);
  expect(ajuda).toBeLessThan(entra);
  expect(tela).not.toContain('tabindex');
});

// Sem quem mande e-mail, a tela não promete um link que não vai chegar.
test('o link só aparece onde a Silvea manda e-mail', () => {
  const [com, link, sem, gerencia] = ['{#if clinica.recupera}', '<Esqueci {email} />', '{:else}<div class="pilha">', 'Fale com a gerência'].map((x) => tela.indexOf(x)) as [number, number, number, number];
  expect(com).toBeGreaterThan(0);
  expect([com, link, sem, gerencia]).toEqual([com, link, sem, gerencia].toSorted((a, b) => a - b));
});
