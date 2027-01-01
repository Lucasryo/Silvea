import { describe, expect, it } from 'vitest';
import { pareceP } from '../menu/frase';
import { entende } from './entende';

// Uma terça.
const HOJE = '2026-12-22';
const e = (t: string) => { const p = entende(t, HOJE); return p && [p.tema, p.quando.de, p.quando.ate, p.quem]; };

describe('pergunta em português', () => {
  it('dinheiro olha para trás', () => {
    expect(e('Quanto entrou hoje?')).toEqual(['entrou', HOJE, HOJE, '']);
    expect(e('quanto faturamos no mês passado')).toEqual(['entrou', '2026-11-01', '2026-11-30', '']);
    expect(e('quanto gastamos em outubro')).toEqual(['saiu', '2026-10-01', '2026-10-31', '']);
    expect(e('quanto entrou na segunda')).toEqual(['entrou', '2026-12-21', '2026-12-21', '']);
    expect(e('quanto entrou na terça')).toEqual(['entrou', '2026-12-15', '2026-12-15', '']);
    expect(e('quem está devendo')?.[0]).toBe('deve');
    // Quem falta chegar ainda vem. Quem faltou não veio.
    for (const t of ['quem falta chegar?', 'quem ainda não chegou?', 'qts faltam chegar']) expect(e(t)?.[0]).toBe('quem_vem');
    expect(e('quem faltou hoje?')?.[0]).toBe('faltou');
    expect(e('quem falta confirmar?')?.[0]).toBe('confirmar');
  });
  it('agenda olha para a frente', () => {
    expect(e('quem falta confirmar amanhã?')).toEqual(['confirmar', '2026-12-23', '2026-12-23', '']);
    expect(e('Próximo horário livre da Dra. Marina')).toEqual(['livre', HOJE, HOJE, 'marina']);
    expect(e('tem vaga na sexta com o Davi')).toEqual(['livre', '2026-12-25', '2026-12-25', 'davi']);
    expect(e('quantos pacientes tem amanhã')).toEqual(['quem_vem', '2026-12-23', '2026-12-23', '']);
    expect(e('quantos horários marcados em janeiro')?.slice(0, 3)).toEqual(['quem_vem', '2027-01-01', '2027-01-31']);
  });
  it('vaga dita do jeito que se fala, com a parte do dia', () => {
    const v = (t: string) => { const p = entende(t, HOJE)!; return [p.tema, p.quando.de, p.quem, p.turno?.diz ?? '', p.aberto]; };
    expect(v('tem horário com a Dra. Marina quinta de tarde?')).toEqual(['livre', '2026-12-24', 'marina', 'à tarde', false]);
    expect(v('tem vaga amanhã de manhã?')).toEqual(['livre', '2026-12-23', '', 'de manhã', false]);
    expect(v('tem vaga amanhã?')).toEqual(['livre', '2026-12-23', '', '', false]);
    expect(v('quando o Dr. Davi pode?')).toEqual(['livre', HOJE, 'davi', '', true]);
    expect(v('tem hora na sexta depois das 15h?')).toEqual(['livre', '2026-12-25', '', 'depois das 15h', false]);
    expect(v('dá para marcar hoje antes das 10:30')).toEqual(['livre', HOJE, '', 'antes das 10:30', false]);
    expect(entende('tem horário marcado amanhã?', HOJE)?.tema).toBe('quem_vem');
  });
  it('faltas, espera e estoque', () => {
    expect(e('quem faltou na semana passada')).toEqual(['faltou', '2026-12-14', '2026-12-20', '']);
    expect(e('quantos atendemos ontem')).toEqual(['atendidos', '2026-12-21', '2026-12-21', '']);
    expect(e('quem está esperando')?.[0]).toBe('esperando');
    expect(e('o que está acabando no estoque')?.[0]).toBe('acabando');
  });
  it('o dia escrito é o do lado para onde a pergunta olha', () => {
    const em = (hoje: string, t: string) => { const q = entende(t, hoje)!.quando; return [q.de, q.ate, q.diz]; };
    const um = (d: string, diz: string) => [d, d, diz];
    // Na virada do ano, o dinheiro é o de dezembro que passou, e a agenda é a de janeiro que vem.
    expect(em('2027-01-02', 'quanto entrou em 28/12?')).toEqual(um('2026-12-28', 'em 28/12/2026'));
    expect(em('2027-01-02', 'quem faltou 30/12')).toEqual(um('2026-12-30', 'em 30/12/2026'));
    expect(em('2026-12-28', 'quem vem dia 05/01?')).toEqual(um('2027-01-05', 'em 05/01/2027'));
    expect(em('2026-12-28', 'tem vaga em 4/1?')).toEqual(um('2027-01-04', 'em 04/01/2027'));
    // No meio do ano nada muda, e hoje é dos dois lados.
    expect(em('2026-12-22', 'quanto entrou em 10/12')).toEqual(um('2026-12-10', 'em 10/12'));
    expect(em('2026-12-22', 'quem vem 22/12')).toEqual(um('2026-12-22', 'em 22/12'));
    expect(em('2026-12-22', 'quanto entrou 22/12')).toEqual(um('2026-12-22', 'em 22/12'));
    // Por extenso é o dia, e não o mês inteiro.
    expect(em('2027-01-02', 'quanto entrou em 28 de dezembro?')).toEqual(um('2026-12-28', 'em 28/12/2026'));
    expect(em('2026-12-28', 'quem vem no dia 1º de março')).toEqual(um('2027-03-01', 'em 01/03/2027'));
    // Só o número do dia.
    expect(em('2027-01-02', 'quanto entrou no dia 30')).toEqual(um('2026-12-30', 'em 30/12/2026'));
    expect(em('2026-12-28', 'quem vem dia 5')).toEqual(um('2027-01-05', 'em 05/01/2027'));
    expect(em('2027-03-01', 'quanto entrou no dia 31?')).toEqual(um('2027-01-31', 'em 31/01'));
    expect(em('2027-03-10', 'quanto entrou em 29/02')).toEqual(um('2024-02-29', 'em 29/02/2024'));
  });
  it('o ano escrito vale como foi escrito', () => {
    const em = (hoje: string, t: string) => { const q = entende(t, hoje)!.quando; return [q.de, q.ate, q.diz]; };
    for (const t of ['quanto entrou 15/12/2026', 'quanto entrou em 15/12/26?', 'quanto entrou em 15 de dezembro de 2026']) expect(em('2027-01-02', t)).toEqual(['2026-12-15', '2026-12-15', 'em 15/12/2026']);
    expect(em('2027-01-02', 'quem vem 15/12/2026')[0]).toBe('2026-12-15');
    expect(em('2026-12-22', 'quanto entrou em dezembro de 2025')).toEqual(['2025-12-01', '2025-12-31', 'em dezembro de 2025']);
    expect(em('2026-12-22', 'quanto entrou em 03/2026')).toEqual(['2026-03-01', '2026-03-31', 'em março']);
    // O nome do mês não é o nome de ninguém.
    expect(entende('quem faltou em 3 de dezembro com a Marina', '2026-12-22')?.quem).toBe('marina');
    expect(entende('faltas de novembro', '2026-12-22')?.quem).toBe('');
  });
  it('se o sistema valeu é conta do mês', () => {
    expect(e('A Silvea se pagou?')).toEqual(['valeu', '2026-12-01', '2026-12-31', '']);
    expect(e('valeu a pena em novembro')?.slice(0, 3)).toEqual(['valeu', '2026-11-01', '2026-11-30']);
  });
  it('o que não é pergunta conhecida fica de fora', () => {
    expect(entende('qual o sentido da vida', HOJE)).toBeNull();
    expect(pareceP('Nair Coelho')).toBe(false);
    expect(pareceP('quem faltou')).toBe(true);
    expect(e('quanto entrou em 31/02')?.slice(1, 3)).toEqual([HOJE, HOJE]);
  });
});

describe('de remédio e de pessoa', () => {
  const m = (t: string) => { const p = entende(t, HOJE); return p?.remedio ? [p.remedio.quer, p.remedio.nome, p.remedio.quem] : p?.tema; };
  const g = (t: string) => { const p = entende(t, HOJE); return p?.pessoa ? [p.pessoa.quer, p.pessoa.quem] : p?.tema; };
  it('lê o remédio e para quem', () => {
    expect(m('Posso dar amoxicilina para a Nair?')).toEqual(['posso', 'amoxicilina', 'nair']);
    expect(m('posso receitar losartana 50 mg pra Nair Coelho')).toEqual(['posso', 'losartana 50 mg', 'nair coelho']);
    expect(m('posso prescrever dipirona para ela?')).toEqual(['posso', 'dipirona', '']);
    expect(m('a Nair pode tomar ibuprofeno?')).toEqual(['posso', 'ibuprofeno', 'nair']);
    expect(m('A Nair tem alergia a dipirona?')).toEqual(['posso', 'dipirona', 'nair']);
    expect(m('qual a dose de amoxicilina para criança?')).toEqual(['dose', 'amoxicilina', '']);
    expect(m('qual a dose de dipirona para a Nair?')).toEqual(['dose', 'dipirona', 'nair']);
    expect(m('dose de amoxicilina pra ela')).toEqual(['dose', 'amoxicilina', '']);
    expect(m('qual a dose de amoxicilina para o Lucas Prado')).toEqual(['dose', 'amoxicilina', 'lucas prado']);
    expect(m('qual a dose para a Nair de amoxicilina?')).toEqual(['dose', 'amoxicilina', 'nair']);
    expect(m('quantos mg de amoxicilina dou para a Nair?')).toEqual(['dose', 'amoxicilina', 'nair']);
    expect(m('quantas gotas de dipirona para o Lucas?')).toEqual(['dose', 'dipirona', 'lucas']);
    expect(m('dose de dipirona para dor de cabeça')).toEqual(['dose', 'dipirona', '']);
    expect(m('qual a dose de dipirona')).toEqual(['dose', 'dipirona', '']);
    expect(m('posso dar apoquel pro Thor?')).toEqual(['posso', 'apoquel', 'thor']);
    expect(m('bula do apoquel pro Thor')).toEqual(['geral', 'apoquel', 'thor']);
    expect(m('posso dar dipirona pro cachorro Thor')).toEqual(['posso', 'dipirona', 'thor']);
    expect(m('dipirona faz mal para a Nair?')).toEqual(['posso', 'dipirona', 'nair']);
    expect(m('posso dar dipirona?')).toEqual(['posso', 'dipirona', '']);
    expect(m('bula da dipirona')).toEqual(['geral', 'dipirona', '']);
    expect(m('losartana é controlado?')).toEqual(['geral', 'losartana', '']);
    expect(m('clonazepam precisa de receita especial?')).toEqual(['geral', 'clonazepam', '']);
    expect(m('para que serve a nimesulida?')).toEqual(['geral', 'nimesulida', '']);
    expect(m('dúvida sobre o remédio enalapril')).toEqual(['geral', 'enalapril', '']);
    expect(m('ibuprofeno interage com losartana?')?.[0]).toBe('junto');
    expect(m('posso misturar dipirona com ibuprofeno?')?.[0]).toBe('junto');
    expect(m('o que a Nair toma?')).toEqual(['usa', '', 'nair']);
    expect(m('remédios da Nair')).toEqual(['usa', '', 'nair']);
  });
  it('lê o que se quer saber da pessoa', () => {
    expect(g('Resumo da Nair')).toEqual(['tudo', 'nair']);
    expect(g('o que preciso saber da Nair Coelho?')).toEqual(['tudo', 'nair coelho']);
    expect(g('resumo dela')).toEqual(['tudo', '']);
    expect(g('quem é o Lucas?')).toEqual(['tudo', 'lucas']);
    expect(g('a Nair deve alguma coisa?')).toEqual(['deve', 'nair']);
    expect(g('a Nair está devendo?')).toEqual(['deve', 'nair']);
    expect(g('quais as alergias da Nair?')).toEqual(['alergia', 'nair']);
    expect(g('a Nair tem alergia?')).toEqual(['alergia', 'nair']);
    for (const t of ['a Nair tem alergia a quê?', 'A Nair é alérgica?', 'alergia da Nair', 'a Nair é alérgica a quê', 'a Nair tem alergia a algum remédio?', 'a Nair tem alergia de quê?', 'a que a Nair é alérgica?', 'que alergia a Nair tem?', 'quais alergias a Nair tem?']) expect(g(t), t).toEqual(['alergia', 'nair']);
    for (const t of ['tem alergia a quê?', 'ela é alérgica?', 'ela tem alergia a quê?', 'tem alergia?', 'alérgica a quê?', 'tem alguma alergia?', 'alergias dela', 'alergia?', 'ela tem alergia a alguma coisa?', 'o paciente tem alergia a que remédio?']) expect(g(t), t).toEqual(['alergia', '']);
    expect(g('quando a Nair veio pela última vez?')).toEqual(['veio', 'nair']);
    expect(g('última consulta da Nair')).toEqual(['veio', 'nair']);
    expect(g('qdo foi a ultima consulta da nair')).toEqual(['veio', 'nair']);
    expect(g('qto a nair ta devendo')).toEqual(['deve', 'nair']);
    expect(g('quando a Nair volta?')).toEqual(['volta', 'nair']);
    expect(g('próxima sessão do Lucas')).toEqual(['volta', 'lucas']);
  });
  it('não toma o lugar do que já era outra coisa', () => {
    for (const [t, tema] of [['quem está devendo?', 'deve'], ['resumo do dia', undefined], ['quem é o próximo?', undefined], ['próximo horário livre da Dra. Marina', 'livre'], ['quanto entrou hoje', 'entrou'], ['posso passar a Nair para amanhã?', undefined], ['posso dar desconto para a Nair?', undefined], ['quem tem alergia?', undefined], ['quantos horários para a Marina?', undefined], ['quantas pessoas para o Davi hoje?', 'atendidos'], ['quem vem amanhã?', 'quem_vem'], ['última consulta do dia', 'atendidos'], ['receita amoxicilina 500 para a Nair', undefined], ['marca a Nair amanhã às 15h', undefined], ['atestado de 2 dias para a Nair', undefined]] as const) {
      const p = entende(t, HOJE);
      expect(p?.remedio ?? p?.pessoa, t).toBeUndefined();
      if (tema) expect(p?.tema, t).toBe(tema);
    }
  });
});

describe('quem conta uma alergia não está perguntando', () => {
  const p = (t: string) => { const x = entende(t, '2026-12-21')?.pessoa; return x?.quer === 'anota' ? [x.quem, x.alergias] : null; };
  it.each([
    ['a Ana é alérgica a penicilina', ['ana', ['penicilina']]],
    ['Nair tem alergia a dipirona e AAS', ['nair', ['dipirona', 'aas']]],
    ['ela é alérgica a penicilina, registra aí', ['', ['penicilina']]],
    ['registra alergia a dipirona na ficha da Nair', ['nair', ['dipirona']]],
    ['anota que o Caio tem alergia a sulfa', ['caio', ['sulfa']]],
  ])('%s', (t, v) => expect(p(t)).toEqual(v));
  it('a pergunta continua pergunta', () => {
    for (const t of ['a Nair tem alergia a dipirona?', 'a Nair tem alergia a quê?', 'a Nair tem alergia a quê', 'quem tem alergia a dipirona?', 'posso dar dipirona para a Nair']) expect(p(t), t).toBeNull();
  });
});
