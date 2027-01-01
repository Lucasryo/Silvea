import { describe, expect, it, vi } from 'vitest';

vi.hoisted(() => {
  const ouve = { addEventListener: () => {} };
  Object.assign(globalThis, ouve, { location: { pathname: '/', search: '' }, document: { ...ouve, hidden: false } });
});
import { acha, LUGARES, pontua, semPlural } from './onde';

const primeiros = (q: string): string[] => acha(LUGARES, (l) => ({ nome: l.t, busca: l.busca }), q).slice(0, 3).map((l) => l.t);

describe('a busca entende como a pessoa chama', () => {
  /** Buscas de quem usa: antes, nenhuma delas achava nada. */
  it.each([
    ['convidar alguém', 'Convidar alguém para a equipe'],
    ['nova pessoa', 'Convidar alguém para a equipe'],
    ['adicionar funcionário', 'Convidar alguém para a equipe'],
    ['cadastrar secretária', 'Convidar alguém para a equipe'],
    ['permissão', 'Mudar o que alguém pode ver e fazer'],
    ['mudar permissão', 'Mudar o que alguém pode ver e fazer'],
    ['permissões da equipe', 'Mudar o que alguém pode ver e fazer'],
    ['demitir', 'Tirar alguém da equipe'],
    ['mudar horário', 'Horário de quem atende'],
    ['horário da médica', 'Horário de quem atende'],
    ['pausa para o almoço', 'Horário de quem atende'],
    ['férias', 'Férias ou folga'],
    ['bloquear agenda', 'Bloquear um horário da agenda'],
    ['feriado', 'Fechar um dia da clínica'],
    ['lista de espera', 'Lista de espera'],
    ['criar serviço', 'Serviço novo'],
    ['novo serviço', 'Serviço novo'],
    ['mudar preço', 'Mudar o preço de um serviço'],
    ['reajuste', 'Reajustar os preços'],
    ['convênio', 'Cadastrar um convênio'],
    ['plano de saúde', 'Cadastrar um convênio'],
    ['unimed', 'Cadastrar um convênio'],
    ['guia', 'Guias para digitar no portal'],
    ['tiss', 'Guias para digitar no portal'],
    ['faturar convênio', 'Guias para digitar no portal'],
    ['glosa', 'O que o convênio negou'],
    ['recusa do convênio', 'O que o convênio negou'],
    ['atestado', 'Documento novo'],
    ['pedido de exame', 'Documento novo'],
    ['modelo de atestado', 'Modelos de documento'],
    ['como foi o mês', 'Como foi o mês'],
    ['faturamento', 'Como foi o mês'],
    ['desfazer', 'Desfazer o que foi feito'],
    ['lixeira', 'Desfazer o que foi feito'],
    ['quem apagou', 'Quem mudou ou apagou'],
    ['logo', 'Dados que saem no papel'],
    ['chave pix', 'Chave Pix da clínica'],
    ['conta bancária', 'Chave Pix da clínica'],
    ['fatura', 'Trocar o cartão ou ver a fatura'],
    ['trocar cartão', 'Trocar o cartão ou ver a fatura'],
    ['trocar minha senha', 'Trocar a senha'],
    ['esqueci o pin', 'Criar ou trocar o PIN'],
    ['modo escuro', 'Tela escura ou clara'],
    ['tema', 'Tela escura ou clara'],
    ['crm', 'O meu carimbo'],
    ['frases', 'Frases prontas'],
    ['textos prontos', 'Frases prontas'],
    ['sair', 'Sair da Silvea'],
    ['a4', 'Tamanho do papel e impressora'],
    ['impressora', 'Tamanho do papel e impressora'],
    ['avaliação', 'O que acharam do atendimento'],
    ['tv', 'Tela da sala de espera'],
    ['quem ligou', 'Quem está na linha?'],
    ['definir meta', 'Meta do mês'],
    ['comissão', 'Quanto cada pessoa recebe'],
    ['assinar receitas', 'Assinar o que falta'],
    ['celular perdido', 'Segunda chave no celular'],
  ])('%s', (q, t) => expect(primeiros(q)).toContain(t));

  it('o nome vale mais que o assunto, e palavra sem resposta não traz nada', () => {
    expect(primeiros('senha')[0]).toBe('Trocar a senha');
    expect(primeiros('xilofone')).toEqual([]);
    expect(primeiros('de')).toEqual([]);
    expect(primeiros('mudar')).not.toEqual([]);
    expect(pontua('Lista de espera', 'fila', ['lista'])).toBeGreaterThan(pontua('Convidar', 'lista', ['lista']));
  });
  it('singular e plural são a mesma busca', () => {
    expect(['permissões', 'horários', 'papeis', 'mensagens', 'valores', 'pix', 'mes'].map((x) => semPlural(x.normalize('NFD').replace(/[\u0300-\u036f]/g, '')))).toEqual(['permissao', 'horario', 'papel', 'mensagem', 'valor', 'pix', 'mes']);
  });
  it('nenhum nome repetido: a lista usa o nome como chave', () => {
    expect(new Set(LUGARES.map((l) => l.t)).size).toBe(LUGARES.length);
  });
});
