import { expect, it } from 'vitest';
import { partesDe } from './partes';

it('quem trabalha só abre Recados nas tarefas, e não numa conversa sem ninguém', () => {
  const pode = { mensagens: true, respostas: false, ia: false };
  expect(partesDe(true, pode)).toEqual(['tarefas', 'mensagens']);
  expect(partesDe(false, pode)).toEqual(['conversas', 'tarefas', 'mensagens', 'passagem', 'mural']);
  expect(partesDe(false, { mensagens: false, respostas: true, ia: true })).toEqual(['conversas', 'tarefas', 'passagem', 'mural', 'respostas', 'ia']);
});
