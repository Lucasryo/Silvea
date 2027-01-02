// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import Perguntas from './Perguntas.svelte';

let tela: Record<string, unknown> | undefined;
afterEach(() => {
  if (tela) void unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
});

it('a coluna estranha mostra três exemplos e cinco toques, e quem não vê prontuário só sabe que há texto', () => {
  const [ondiz, onguarda] = [vi.fn(), vi.fn()];
  const colunas = [
    { nome: 'Nome', campo: 'nome', exemplos: ['Ana'] },
    { nome: 'Empolou com', campo: null, exemplos: ['dipirona', '', 'iodo', 'látex'], pergunta: true, cheias: 4 },
    { nome: 'Conversa', campo: null, exemplos: [], fechada: true, pergunta: true, cheias: 31 },
  ];
  tela = mount(Perguntas, { target: document.body, props: { colunas, mapa: ['nome', null, null], tipo: 'pacientes', ondiz, onguarda } }) as Record<string, unknown>;
  flushSync();
  const t = document.body.textContent ?? '';
  expect(t).toContain('Há 2 colunas que não reconheci');
  expect(t).toContain('“dipirona”, “iodo”, “látex”');
  expect(t).toContain('31 linhas têm algo escrito. Só quem vê prontuário lê.');
  const b = [...document.querySelectorAll<HTMLButtonElement>('button')];
  expect(b.slice(0, 5).map((x) => x.textContent)).toEqual(['Alergia', 'Remédio', 'Saúde', 'Cadastro', 'Deixar só guardado']);
  b[0]!.click();
  expect(ondiz).toHaveBeenCalledWith(1, 'alergias');
  b.at(-1)!.click();
  expect(onguarda).toHaveBeenCalledOnce();
});
