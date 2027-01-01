import { describe, expect, it } from 'vitest';
import type { FolhaDaReceita } from '../nucleo/tipos';
import { ficaCom } from './dois';
import { ate, comoTomar, completa, deTalonario, diaDela, dicas, doseFalada, extenso, faltaCaneta, faltaDe, folhas, folhasProntas, itemDe, juntaEmUso, leInstrucao, naFarmacia, paraRepetir, totalDepois, unidades } from './leitura';
import { doTexto } from './separa';
import { temDiasCertos } from './ritmo';

describe('repetir a última', () => {
  const i = (nome: string, medicamento_id: string | null = null): { nome: string; medicamento_id: string | null } => ({ nome, medicamento_id });
  it('traz todos os remédios, e não só os três primeiros', () => {
    const cinco = ['Losartana', 'Metformina', 'Sinvastatina', 'Omeprazol', 'AAS'].map((n) => i(n));
    expect(paraRepetir(cinco, []).map((x) => x.nome)).toEqual(['Losartana', 'Metformina', 'Sinvastatina', 'Omeprazol', 'AAS']);
  });
  it('não repete o que já está na receita', () => {
    expect(paraRepetir([i('Losartana 50 mg', 'a'), i('Chá da casa')], [i('Losartana', 'a')])).toEqual([i('Chá da casa')]);
  });
});

describe('como tomar', () => {
  it.each([
    ['1 comprimido de 8 em 8 horas por 5 dias, depois de comer', 1, 3, 5, 15],
    ['1 comprimido uma vez por dia, uso contínuo', 1, 1, 30, 30],
    ['meio comprimido à noite por 2 semanas', 0.5, 1, 14, 7],
    ['2 cápsulas 2x ao dia por sete dias', 2, 2, 7, 28],
    ['20 gotas a cada 6 horas por 3 dias', 20, 4, 3, 240],
    ['um comprimido de manhã e à noite por 10 dias', 1, 2, 10, 20],
    ['1 comprimido e meio 1x ao dia por 2 dias', 1.5, 1, 2, 3],
    ['5 ml duas vezes por dia por 1 mês', 5, 2, 30, 300],
    // Número por extenso se lê inteiro: "vinte e um dias" já contou como um dia.
    ['1 comprimido de 8 em 8 horas por vinte e um dias', 1, 3, 21, 63],
    ['1 comprimido à noite por 21 (vinte e um) dias', 1, 1, 21, 21],
    ['1 comprimido à noite por trinta e uma semanas', 1, 1, 217, 217],
    ['vinte e cinco gotas duas vezes por dia por quarenta e cinco dias', 25, 2, 45, 2250],
    ['um comprimido à noite por cento e vinte dias', 1, 1, 120, 120],
    ['um comprimido à noite por trezentos e sessenta e cinco dias', 1, 1, 365, 365],
    ['1 comprimido à noite por cem dias', 1, 1, 100, 100],
  ])('%s', (f, dose, vezes, dias, q) => {
    expect(leInstrucao(f)).toMatchObject({ dose, vezes, dias, quantidade: q, completa: true });
  });
  it.each([
    ['5 ml à noite por vinte e um dias', 21, 105],
    ['1 comprimido de manhã por cento e vinte dias', 120, 120],
    ['1 comprimido de 12/12h por dez dias', 10, 20],
    ['1 comprimido de 8/8 por 5 dias', 5, 15],
    ['5ml de oito em oito horas por 7 dias', 7, 105],
    ['1 e meio comprimido 1x ao dia por 2 dias', 2, 3],
    ['1 comprimido no café, 1 no almoço e 1 no jantar por 7 dias', 7, 21],
    ['1 comprimido de manhã e 2 à noite por 10 dias', 10, 30],
    ['5 ml de manhã e 10 ml à noite por 10 dias', 10, 150],
    ['De manhã, 1 comprimido; à noite, 2 comprimidos, por 10 dias', 10, 30],
    ['1 comprimido de manhã, à tarde e à noite por 10 dias', 10, 30],
    ['1 comprimido no café da manhã, em jejum, por 10 dias', 10, 10],
    ['1 comprimido com 200 ml de água, de 8 em 8 horas por 5 dias', 5, 15],
    ['1 comprimido de manhã por 10 dias. Não tomar à noite', 10, 10],
    ['1 comprimido de manhã, não tomar à noite, por 10 dias', 10, 10],
    ['1 comprimido depois do almoço e do jantar por 5 dias', 5, 10],
    ['1 comprimido à noite, no máximo 3 comprimidos, por 5 dias', 5, 5],
  ])('soma as doses do dia: %s', (f, dias, q) => {
    expect(leInstrucao(f)).toMatchObject({ dias, quantidade: q, incerta: false, completa: true });
  });
  it.each([
    '5 ml agora e depois 2,5 ml de 12 em 12 horas por 4 dias',
    '2 comprimidos de manhã por 3 dias, depois 1 de manhã por 3 dias',
    '1 comprimido de 8/8h por 5 dias e depois 1 ao dia por 5 dias',
    '1 comprimido de 8 em 8 horas e 2 comprimidos ao deitar por 5 dias',
    '2 comprimidos no primeiro dia e 1 ao dia por 4 dias',
  ])('não soma o que não tem certeza, e pede a quantidade: %s', (f) => {
    const i = itemDe({ id: null, nome: 'Prednisona 5 mg', unidade: 'comprimido', tipo: 'simples' }, f);
    expect(leInstrucao(f)).toMatchObject({ quantidade: 0, incerta: true });
    expect(faltaDe(i)).toBe('a quantidade');
    // O que a pessoa leva diz a frase inteira, e não um dia que não existe.
    expect(diaDela([i], '2026-12-21')).toEqual({ horas: [], notas: [{ nome: i.nome, texto: `como está na receita: ${f}.` }] });
  });
  it('o dia da pessoa mostra a dose de cada hora', () => {
    const i = itemDe({ id: null, nome: 'Losartana', unidade: 'comprimido', tipo: 'simples' }, '1 comprimido no café e 2 no jantar por 7 dias');
    expect(diaDela([i], '2026-12-21').horas).toEqual([{ h: 8, toma: ['1 comprimido de Losartana'] }, { h: 19, toma: ['2 comprimidos de Losartana'] }]);
  });
  it('todo prazo que cabe na receita se lê por extenso', () => {
    const errados = Array.from({ length: 365 }, (_, i) => i + 1).filter((n) => leInstrucao(`1 comprimido à noite por ${extenso(n)} dias`).quantidade !== n);
    expect(errados).toEqual([]);
  });
  it('a quantidade acompanha a duração, e a digitada à mão continua', () => {
    const [sete, quatorze] = ['1 cápsula de 12 em 12 horas por 7 dias', '1 cápsula de 12 em 12 horas por 14 dias'];
    // Veio de "Você costuma receitar", com 14 que saíram da conta: vira 28.
    expect(totalDepois({ total: 14, quantidade: 14 }, sete, quatorze)).toBe(0);
    expect(totalDepois({ total: 0, quantidade: 14 }, sete, quatorze)).toBe(0);
    // Digitada à mão, fica enquanto a frase não disser outra conta.
    expect(totalDepois({ total: 20, quantidade: 20 }, sete, `${sete}, depois de comer`)).toBe(20);
    expect(totalDepois({ total: 0, quantidade: 20 }, sete, `${sete}, depois de comer`)).toBe(20);
    expect(totalDepois({ total: 20, quantidade: 20 }, sete, quatorze)).toBe(0);
  });
  describe('dias e uso contínuo na mesma frase', () => {
    const m = { id: null, nome: 'Paracetamol 500 mg', unidade: 'comprimido', tipo: 'simples' as const };
    const dose = '1 comprimido de 8 em 8 horas';
    it.each([
      [`${dose} por 7 dias uso contínuo`, '7 dias', `${dose} por 7 dias`, `${dose} uso contínuo`],
      [`${dose}, uso contínuo, por 7 dias, depois de comer`, '7 dias', `${dose}, por 7 dias, depois de comer`, `${dose}, uso contínuo, depois de comer`],
      [`${dose} por sete dias ou uso contínuo.`, 'sete dias', `${dose} por sete dias.`, `${dose} uso contínuo.`],
      ['5 ml de 8 em 8 horas durante 2 semanas, contínuo', '2 semanas', '5 ml de 8 em 8 horas durante 2 semanas', '5 ml de 8 em 8 horas, contínuo'],
      [`${dose} por 1 mês em uso contínuo`, '1 mês', `${dose} por 1 mês`, `${dose} em uso contínuo`],
      [`${dose} por 7 (sete) dias, uso contínuo`, '7 (sete) dias', `${dose} por 7 (sete) dias`, `${dose}, uso contínuo`],
      [`${dose} para 7 dias, uso contínuo`, '7 dias', `${dose} para 7 dias`, `${dose}, uso contínuo`],
      [`${dose} por vinte e um dias, uso contínuo`, 'vinte e um dias', `${dose} por vinte e um dias`, `${dose}, uso contínuo`],
      [`${dose} por onze dias, uso contínuo`, 'onze dias', `${dose} por onze dias`, `${dose}, uso contínuo`],
      // O que não é prazo fica na frase, e o prazo de verdade ainda pede a escolha.
      [`${dose} por 7 dias, uso contínuo. Caixa para 30 dias`, '7 dias', `${dose} por 7 dias. Caixa para 30 dias`, `${dose}, uso contínuo. Caixa para 30 dias`],
      [`${dose} por 40 (quarenta) dias, uso contínuo, retorno em 60 (sessenta) dias`, '40 (quarenta) dias', `${dose} por 40 (quarenta) dias, retorno em 60 (sessenta) dias`, `${dose}, uso contínuo, retorno em 60 (sessenta) dias`],
    ])('%s pede que a pessoa escolha', (f, fala, dias, sempre) => {
      const i = itemDe(m, f);
      expect(i).toMatchObject({ dias: null, continuo: false, quantidade: null });
      expect(faltaDe(i)).toBe(`escolher entre ${fala} e uso contínuo`);
      expect(leInstrucao(f).completa).toBe(false);
      expect([ficaCom('dias', f), ficaCom('sempre', f)]).toEqual([dias, sempre]);
      for (const x of [dias, sempre]) expect(faltaDe(itemDe(m, x))).toBe('');
    });
    it('o número repetido entre parênteses conta uma vez', () => {
      expect(itemDe(m, `${dose} por 7 (sete) dias`)).toMatchObject({ dias: 7, continuo: false, quantidade: 21 });
    });
    it.each([
      ['1 comprimido à noite, 1 dia sim, 1 dia não, por 30 dias', 30], ['1 comprimido à noite a cada 3 dias por 30 dias', 30],
      ['1 comprimido à noite, 5 dias por semana, durante 2 semanas', 14], ['Receita válida por 6 meses. 1 comprimido à noite por 7 dias', 7],
      [ficaCom('dias', '1 comprimido à noite, 1 dia sim, 1 dia não, por 30 dias, uso contínuo'), 30],
    ])('%s dura %i dias', (f, dias) => {
      // Em dias certos, a quantidade é de quem receita: 30 dias não são 30 comprimidos.
      expect(itemDe(m, f)).toMatchObject({ dias, continuo: false, quantidade: temDiasCertos(f) ? null : dias });
      // Em dias certos a folha traz a frase inteira antes do último dia: ver ritmo.test.ts.
      expect(diaDela([itemDe(m, f)], '2026-12-21').notas[0]?.texto.toLowerCase()).toMatch(new RegExp(`(?:^|\\. )até ${ate('2026-12-21', dias)}\\.$`));
    });
    it.each([
      ['1 comprimido à noite, uso contínuo, receita válida por 6 meses', 30],
      // A caixa diz para quanto tempo é a quantidade, e a cartela com pausa também.
      ['1 comprimido à noite, uso contínuo. Quantidade para 60 dias', 60], ['1 comprimido à noite por 21 dias, pausa de 7 dias, uso contínuo', 21],
    ])('em uso contínuo, %s sugere %i', (f, quantidade) => {
      expect(itemDe(m, f)).toMatchObject({ dias: null, continuo: true, quantidade });
    });
    it.each([
      '1 comprimido por dia, 1 dia sim, 1 dia não, uso contínuo', '1 comprimido à noite a cada 3 dias, uso contínuo', '1 comprimido à noite a cada 21 dias, uso contínuo',
      '1 comprimido à noite, uma vez por semana, uso contínuo', '1 comprimido por dia, 1 dia sim, 1 dia não, por 30 dias',
      '1 comprimido à noite, 3x/semana, uso contínuo', '1 comprimido à noite, seg, qua e sex, uso contínuo', '1 comprimido à noite, 5 dias/semana, uso contínuo',
      '1 comprimido à noite de 15/15 dias, uso contínuo', '1 comprimido à noite com intervalo de 2 dias, uso contínuo', '1 comprimido à noite, dia sim, dia não, por 21 dias, pausa de 7 dias',
      // A dose muda no caminho: 30 comprimidos não dariam para o mês.
      '1 comprimido à noite nos primeiros 7 dias e 2 a seguir, uso contínuo',
    ])('%s pede a quantidade, sem sugerir', (f) => {
      expect(itemDe(m, f).quantidade).toBeNull();
      expect(faltaDe(itemDe(m, f))).toBe('a quantidade');
      expect(faltaDe(itemDe(m, f, 15))).toBe('');
    });
    it('passou a ser em dias certos: a conta de todo dia sai', () => {
      const [todo, certo] = ['1 comprimido à noite por 30 dias', '1 comprimido à noite por 30 dias, 1 dia sim, 1 dia não'];
      for (const total of [0, 30]) expect(totalDepois({ total, quantidade: 30 }, todo, certo)).toBe(0);
      expect(totalDepois({ total: 15, quantidade: 15 }, certo, `${certo}, depois de comer`)).toBe(15);
    });
    it('meio dia é hora, não é prazo', () => {
      expect(itemDe(m, '1 comprimido ao meio dia por 7 dias')).toMatchObject({ dias: 7, quantidade: 7 });
    });
    it('a tela, a quantidade e a folha da pessoa dizem o prazo escolhido', () => {
      const f = `${dose} por 7 dias uso contínuo`;
      expect(itemDe(m, ficaCom('dias', f))).toMatchObject({ dias: 7, continuo: false, quantidade: 21 });
      expect(diaDela([itemDe(m, ficaCom('dias', f))], '2026-12-21').notas[0]?.texto).toBe('até domingo, 27/12.');
      expect(diaDela([itemDe(m, ficaCom('sempre', f))], '2026-12-21').notas[0]?.texto).toBe('todos os dias.');
      expect(diaDela([itemDe(m, f)], '2026-12-21').notas[0]?.texto).toBe('falta escolher até quando.');
      // Assinada antes desta conferência: a folha da pessoa não escolhe por ela.
      expect(diaDela([{ ...itemDe(m, f), continuo: true }], '2026-12-21').notas[0]?.texto).toContain('7 dias e também uso contínuo');
    });
    it.each([
      `${dose} por 7 dias`, `${dose}, uso contínuo`, `${dose}, uso contínuo, retorno em 30 dias`,
      '1 comprimido a cada 3 dias, uso contínuo', '1 comprimido uma vez por dia, 5 dias por semana, uso contínuo',
      '1 comprimido uma vez por dia por 21 dias, pausa de 7 dias, uso contínuo', '2 comprimidos à noite por 7 dias, depois 1 comprimido, uso contínuo',
      '1 comprimido 1 dia sim, 1 dia não, uso contínuo', '1 comprimido à noite, 1 (um) dia sim e 1 (um) dia não, uso contínuo',
      '1 comprimido à noite nos primeiros 7 dias e 2 a seguir, uso contínuo', `${dose}, uso contínuo. Caixa para 30 dias`,
      `${dose}, uso contínuo. 1 caixa com 30 comprimidos para 30 dias`, `${dose}, uso contínuo, receita válida por 6 meses`,
      `${dose}, uso contínuo. Validade: 6 meses`, `${dose}, uso contínuo, retorno em 30 (trinta) dias`,
      '1 comprimido ao meio dia, uso contínuo', '1 comprimido a cada vinte e um dias, uso contínuo',
      `${dose}, uso contínuo, retorno em quarenta e cinco dias`, `${dose}, uso contínuo. Cartela com vinte e um comprimidos para vinte e um dias`,
    ])('%s segue como estava', (f) => {
      expect(leInstrucao(f).dois).toBe('');
      expect([ficaCom('dias', f), ficaCom('sempre', f)]).toEqual([f, f]);
    });
  });
  it('de 8 em 8 horas não vira dose', () => {
    expect(leInstrucao('de 8 em 8 horas').dose).toBe(0);
  });
  it('se necessário não entra no relógio', () => {
    const l = leInstrucao('1 comprimido se tiver dor, de 6 em 6 horas por 3 dias');
    expect(l).toMatchObject({ seNecessario: true, vezes: 4 });
  });
  it('mostra sempre o pedaço que falta', () => {
    let f = '';
    for (const e of ['1 comprimido', 'de 8 em 8 horas', 'por 5 dias']) {
      const d = dicas(leInstrucao(f), 'comprimido')[0]!;
      expect(d.t).toBe(e);
      f = completa(f, d);
    }
    expect(leInstrucao(f).completa).toBe(true);
    expect(dicas(leInstrucao(f), 'comprimido').map((x) => x.t)).toContain('depois de comer');
  });
  it('para animal, oferece o que se faz com animal', () => {
    const l = leInstrucao('1 comprimido de 12 em 12 horas por 5 dias');
    expect(dicas(l, 'comprimido', true).map((x) => x.t)).toEqual(['junto com a comida', 'em jejum', 'se tiver dor']);
    expect(leInstrucao('1 comprimido de 12 em 12 horas por 5 dias, junto com a comida').extras).toEqual(['junto com a comida']);
  });
});

describe('folha', () => {
  const med = (nome: string, tipo: 'simples' | 'antibiotico' | 'controlado') => itemDe({ id: null, nome, unidade: 'comprimido', tipo }, '1 comprimido à noite por 30 dias');
  it('controlado vai sozinho, e vale a folha que o servidor disse', () => {
    expect(folhas([med('A', 'antibiotico'), med('B', 'controlado')]).map((f) => f.itens.map((i) => i.nome))).toEqual([['A'], ['B']]);
    expect(folhas([{ ...med('A', 'simples'), folha: 'controlado' }])).toMatchObject([{ controlada: true }]);
    expect(folhas([])).toHaveLength(1);
  });
  it('manda contínuo sem último dia e se precisar sem horário', () => {
    const m = { id: null, nome: 'X', unidade: 'comprimido', tipo: 'simples' as const };
    expect(itemDe(m, '1 comprimido uma vez por dia, uso contínuo')).toMatchObject({ dias: null, continuo: true, vezes: 1, quantidade: 30 });
    expect(itemDe(m, '1 comprimido se tiver dor por 3 dias')).toMatchObject({ vezes: null, se_precisar: true, dias: 3 });
    expect(itemDe(m, '')).toMatchObject({ dose: null, vezes: null, dias: null, quantidade: null });
  });
  it('escreve por extenso', () => {
    expect([15, 30, 45, 100, 120].map(extenso)).toEqual(['quinze', 'trinta', 'quarenta e cinco', 'cem', 'cento e vinte']);
  });
  it('plural e gênero', () => {
    expect(doseFalada(0.5, 'cápsula')).toBe('meia cápsula');
    expect(doseFalada(2, 'comprimido')).toBe('2 comprimidos');
    expect(unidades('ml', 5)).toBe('ml');
    expect(unidades('aplicação', 2)).toBe('aplicações');
  });
  it('a dose dos campos aparece quando a frase não diz, e repetir não perde nada', () => {
    const i = { ...itemDe({ id: null, nome: 'Losartana 50 mg', unidade: 'comprimido', tipo: 'simples' as const }, ''), dose: 1, vezes: 1, continuo: true, instrucao: 'De manhã, com água.', quantidade: 60 };
    expect(comoTomar(i)).toBe('1 comprimido uma vez por dia, uso contínuo, de manhã, com água.');
    const casos = [i, { ...i, dose: 0.5, vezes: 3, continuo: false, dias: 7 }, { ...i, dose: 2, vezes: 5, continuo: false, dias: 1, se_precisar: true, instrucao: '' }, { ...i, dose: 2.5, vezes: 2 }];
    for (const c of casos) {
      const { dose, vezes, dias, continuo, se_precisar } = itemDe({ id: null, ...c }, comoTomar(c));
      expect([dose, vezes, dias, continuo, se_precisar]).toEqual([c.dose, c.vezes, c.dias, c.continuo, c.se_precisar]);
    }
    const dela = '1 comprimido de 8 em 8 horas por 7 dias, depois de comer';
    expect(comoTomar(itemDe({ id: null, nome: 'X', unidade: 'comprimido', tipo: 'simples' }, dela))).toBe(dela);
    expect(comoTomar(itemDe({ id: null, nome: 'X', unidade: 'comprimido', tipo: 'simples' }, '1 comprimido'))).toBe('1 comprimido');
  });
  it('monta o dia da pessoa', () => {
    const d = diaDela([itemDe({ id: null, nome: 'X', unidade: 'comprimido', tipo: 'simples' }, '1 comprimido de 8 em 8 horas por 5 dias')], '2026-12-21');
    expect(d.horas.map((h) => h.h)).toEqual([6, 14, 22]);
    expect(d.notas[0]?.texto).toBe('até sexta, 25/12.');
  });
  it('tira remédio e jeito da frase da evolução', () => {
    expect(doTexto('Iniciar losartana 50 mg, 1 comprimido de manhã')).toEqual({ nome: 'losartana 50 mg', como: '1 comprimido de manhã' });
    expect(doTexto('Prescrevo amoxicilina 500 mg, 1 cápsula de 8 em 8 horas por 7 dias.')).toEqual({ nome: 'amoxicilina 500 mg', como: '1 cápsula de 8 em 8 horas por 7 dias' });
    expect(doTexto('Renovo losartana')).toEqual({ nome: 'losartana', como: '' });
    expect(doTexto('Ibuprofeno 400 mg de 8 em 8 horas por 5 dias')).toEqual({ nome: 'Ibuprofeno 400 mg', como: 'de 8 em 8 horas por 5 dias' });
    expect(doTexto('Ibuprofeno 400 mg de 8 em 8 horas, início hoje')).toEqual({ nome: 'Ibuprofeno 400 mg', como: 'de 8 em 8 horas, início hoje' });
    expect(doTexto('Caminhar')).toBeNull();
  });
});
describe('papel da receita', () => {
  it('só mostra o que sai em PDF, e numera quando há mais de uma do mesmo tipo', () => {
    const f = (tipo: 'simples' | 'controle_especial' | 'notificacao') => ({ tipo, itens: [0], vias: [], validade: null, papel: null });
    expect(folhasProntas({ id: 'r', folhas: [f('simples'), f('controle_especial'), f('notificacao'), f('controle_especial')] })).toEqual([
      { nome: 'Receita', caminho: '/receitas/r/papel?folha=0' }, { nome: 'Controle especial 1', caminho: '/receitas/r/papel?folha=1' }, { nome: 'Controle especial 2', caminho: '/receitas/r/papel?folha=3' },
    ]);
  });
  it('diz uma vez por tipo o que a farmácia aceita, e o que ainda pede caneta', () => {
    const f = (tipo: FolhaDaReceita['tipo'], eletronica: boolean, digital?: boolean): FolhaDaReceita => ({ tipo, itens: [0], vias: [], validade: null, farmacia: tipo === 'cuidado' ? null : { eletronica, ate: null, texto: '' }, papel: digital === undefined ? null : { id: 'p', digital } });
    expect(naFarmacia([f('simples', true), f('controle_especial', false), f('controle_especial', false), f('cuidado', true)]).map((x) => [x.nome, x.eletronica])).toEqual([['Receita', true], ['Controle especial', false]]);
    expect(faltaCaneta([f('simples', true, true), f('antimicrobiano', false, false), f('controle_especial', false, false), f('controle_especial', false, false), f('notificacao', false)])).toEqual(['antibiótico', 'controle especial']);
    expect(faltaCaneta([f('antimicrobiano', true, false)])).toEqual([]);
  });
  it('pede o talonário só fora de C1 e C5', () => {
    expect([undefined, 'C1', 'B1', 'A3'].map((lista) => deTalonario(lista ? { lista } : {}))).toEqual([false, false, true, true]);
  });
});

describe('avisos de já em uso', () => {
  const a = (id: string, chave: string, texto: string, trava = false): { id: string; chave: string; texto: string; trava: boolean } => ({ id, chave, texto, trava });
  it('viram um só por remédio, e a ciência vale por todos', () => {
    const l = juntaEmUso([a('1', 'x', 'Losartana já está em uso pela receita de 21/12.'), a('2', 'x', 'Losartana já está em uso pela receita de 11/12.'), a('3', 'y', 'Losartana já está em uso pela receita de 11/12.'), a('4', 'x', 'Losartana aparece duas vezes nesta receita.'), a('5', 'x', 'Losartana: alergia registrada.', true)]);
    expect(l.map((x) => x.ids)).toEqual([['1', '2'], ['3'], ['4'], ['5']]);
    expect(l[0]!.texto).toBe('Losartana já está em uso pelas receitas de 21/12 e 11/12.');
  });
});
