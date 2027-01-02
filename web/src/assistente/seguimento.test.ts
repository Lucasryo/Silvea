import { describe, expect, it } from 'vitest';
import { recepcao } from '../faz/contextos';
import { entende } from '../pergunta/entende';
import { cortesia, paraTodos } from './fala';
import { mesmaPergunta, segue } from './seguimento';

const tudo = { mesa: true, feito: true, horario: true }, feito = { mesa: false, feito: true, horario: true }, nada = { mesa: false, feito: false, horario: false };
describe('a conversa continua', () => {
  it.each([
    ['sim', 'faz'], ['Pode marcar!', 'faz'], ['ok', 'faz'], ['isso, pode', 'faz'], ['não', 'deixa'], ['deixa pra lá', 'deixa'], ['cancela', 'deixa'], ['desfaz isso', 'desfaz'],
  ] as const)('com pedido na mesa: %s', (f, e) => expect(segue(f, tudo)).toBe(e));
  it.each([
    ['manda o comprovante', 'comprovante'], ['e o comprovante?', 'comprovante'], ['emite o comprovante dela', 'comprovante'], ['ops, desfaz', 'desfaz'], ['desmarca', 'desmarca'], ['cancela esse horário', 'desmarca'], ['sim', null],
  ] as const)('depois de feito: %s', (f, e) => expect(segue(f, feito)).toBe(e));
  it('sem nada acima, a frase curta não fala de nada', () => {
    for (const f of ['sim', 'desfaz', 'desmarca', 'manda o comprovante', 'não']) expect(segue(f, nada)).toBeNull();
  });
  it('pedido inteiro nunca é lido como continuação', () => {
    for (const f of ['desmarca a Nair', 'marca a Nair amanhã às 10', 'manda mensagem para a Rosa', 'cancela o Rui de sexta', 'não esquece de ligar para o laboratório']) expect(segue(f, tudo)).toBeNull();
  });
  it('gente educada ganha resposta', () => {
    expect(cortesia('Obrigada!')).toBeTruthy();
    expect(cortesia('bom dia')).toBeTruthy();
    expect(cortesia('marca a Nair')).toBeNull();
  });
});
describe('a mesma pergunta, com outro dia ou outra pessoa', () => {
  const hoje = '2026-12-21';
  it.each([
    ['Quanto entrou ontem?', 'e hoje?', 'entrou', 'hoje'], ['Quanto entrou ontem?', 'e na semana passada', 'entrou', 'na semana passada'], ['Quem falta confirmar amanhã?', 'e na quarta?', 'confirmar', 'na quarta, 23/12'],
    ['Quem faltou hoje?', 'e ontem?', 'faltou', 'ontem'],
  ])('%s %s', (a, f, tema, diz) => expect(entende(mesmaPergunta(a, f)!, hoje)).toMatchObject({ tema, quando: { diz } }));
  it('troca a pessoa e guarda o dia', () => expect(entende(mesmaPergunta('Tem horário livre amanhã com a Marina?', 'e com o Davi?')!, hoje)).toMatchObject({ tema: 'livre', quem: 'davi', quando: { diz: 'amanhã' } }));
  it('e o Davi', () => expect(entende(mesmaPergunta('Próximo horário livre da Marina', 'e o Davi?')!, hoje)).toMatchObject({ tema: 'livre', quem: 'davi' }));
  it('pedido depois de "e" não é pergunta', () => expect(mesmaPergunta('Quanto entrou ontem?', 'e marca a Nair amanhã')).toBeNull());
});
it.each([
  ['Manda a confirmação para todo mundo de amanhã', '2026-12-22'], ['confirma todos os horários de quarta', '2026-12-23'], ['manda lembrete para quem falta confirmar', ''], ['manda confirmação para a Nair', null], ['quem falta confirmar amanhã?', null], ['avisa todo mundo que a impressora voltou', null],
])('para todos: %s', (f, e) => expect(paraTodos(f, recepcao)).toBe(e));
