import { describe, expect, it } from 'vitest';
import { ehOrdem, naoSei, onde } from './alheio';

describe('ordem que a Silvea não cumpre', () => {
  it.each([
    'cadastra o paciente João Souza', 'cadastrar paciente novo', 'novo paciente João', 'lança uma despesa de 200 reais de luz', 'lança 200 reais de gasolina', 'despesa de 50 reais de papel', 'entrada de 500 reais',
    'devolve 100 reais para a Nair', 'quero devolver o dinheiro da Nair', 'preciso cadastrar um paciente', 'pode estornar o pagamento da Nair?', 'por favor, registra a despesa do aluguel', 'dá 10% de desconto na consulta da Nair',
    'exclui a conta do Lucas', 'muda o telefone da Nair', 'fecha o caixa', 'o João chegou, cadastra ele', 'confirma as consultas de amanhã', 'pagar o boleto da luz', 'emite a nota da Nair', 'transfere 300 reais para o Davi', 'como cadastrar um paciente?', 'como eu faço para lançar uma despesa?', 'onde cadastrar um paciente', 'pode cadastrar o João Souza?',
  ])('é ordem: %s', (t) => expect(ehOrdem(t)).toBe(true));
  it.each([
    'quanto entrou ontem', 'quem faltou nesta semana', 'entradas de dezembro', 'despesas de dezembro', 'faltas de hoje', 'pacientes de hoje', 'mostra quem está devendo', 'me diz quanto entrou hoje', 'atendimentos do Davi ontem', 'confirmações de amanhã',
    'faz um resumo do dia', 'horários livres do Davi', 'agenda de amanhã', 'contas atrasadas', 'pagamentos de ontem', 'pagamos quanto em dezembro', 'recebemos bem ontem', 'novos pacientes do mês', 'vagas para amanhã', 'nair coelho', 'dá para marcar amanhã?', 'como foi o mês passado', 'onde está a Nair',
  ])('não é: %s', (t) => expect(ehOrdem(t)).toBe(false));
  it('diz onde se faz, na tela que a pessoa abre', () => {
    expect(onde('cadastra o paciente João')?.telas).toEqual(['pacientes']);
    expect(onde('lança uma despesa de 200 reais de luz')?.telas).toEqual(['caixa']);
    expect(onde('devolve 100 para a Nair')?.telas).toEqual(['caixa']);
    expect(onde('muda o convênio do paciente')?.telas).toEqual(['pacientes']);
    expect(onde('cadastra um convênio')?.telas).toEqual(['convenios']);
    const ve = (r: string) => (r === 'caixa' ? 'Caixa' : null);
    expect(naoSei('lança a despesa de luz', ve)).toEqual({ texto: 'Isso eu não sei fazer, e nada foi feito. Dinheiro que entra e que sai é em Caixa.', tela: { raiz: 'caixa', nome: 'Caixa' } });
    expect(naoSei('cadastra um convênio', ve).texto).toContain('não faz parte do seu acesso');
    expect(naoSei('paga o repasse da Marina', ve, () => false).texto).toBe('Isso eu não sei fazer, e nada foi feito. Repasse não está em uso nesta clínica.');
    expect(naoSei('paga o repasse da Marina', ve, () => true).texto).toContain('não faz parte do seu acesso');
    expect(naoSei('inicia o foguete', ve)).toEqual({ texto: 'Isso eu não sei fazer, e nada foi feito.' });
  });
});
