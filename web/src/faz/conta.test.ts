import { describe, expect, it } from 'vitest';
import { entende } from './entende';
import type { Contexto } from './entende';

/** Quem conta um fato está pedindo para anotar: "a Ângela faltou" vira cartão, e nunca a lista de quem faltou. */
const c = {
  hoje: '2026-12-21', agora: 620, cargo: 'Recepcao', profissionais: [{ id: 'p-marina', nome: 'Dra. Marina Falcão' }, { id: 'p-davi', nome: 'Dr. Davi Arantes' }], tipos: [{ id: 't-cons', nome: 'Consulta' }], remedios: [], equipe: [],
  pode: () => true, tem: () => true, receita: false, exame: false, sozinho: false,
} as unknown as Contexto;
const le = (f: string): string => entende(f, c).passos.map((p) => [p.faz, p.quem?.v, p.dia?.v].filter(Boolean).join(' ')).join(' + ');

describe('o que se conta de alguém vira cartão', () => {
  it.each([
    ['a Ângela Moura faltou', 'faltou Ângela Moura'],
    ['a Nair faltou ontem', 'faltou Nair 2026-12-20'],
    ['a Rosa não veio na sexta', 'faltou Rosa 2026-12-18'],
    ['marca falta pra dona Nair', 'faltou Nair'],
    ['o João chegou', 'chegou João'],
    ['a Nair tá na recepção', 'chegou Nair'],
    ['o Bruno ligou e confirmou', 'confirmou Bruno'],
    ['a Nair cancelou', 'desmarcar Nair'],
    ['a Nair pagou', 'receber Nair'],
    ['a Nair pagou 450 no pix', 'receber Nair'],
  ])('%s', (f, r) => expect(le(f)).toBe(r));

  it.each(['o exame da Nair chegou', 'faltou luz ontem', 'o material não chegou', 'ninguém faltou', 'quem faltou', 'a Nair não faltou', 'a Nair não chegou', 'a Nair não pagou', 'se a Nair faltar', 'a Nair chegou amanhã', 'a encomenda chegou'])('não é de ninguém, ou é o contrário: %s', (f) => {
    expect(le(f)).not.toMatch(/faltou|chegou|confirmou|receber/);
  });
});
