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
    expect(g('quando a Nair veio pela última vez?')).toEqual(['veio', 'nair']);
    expect(g('última consulta da Nair')).toEqual(['veio', 'nair']);
    expect(g('quando a Nair volta?')).toEqual(['volta', 'nair']);
    expect(g('próxima sessão do Lucas')).toEqual(['volta', 'lucas']);
  });
  it('não toma o lugar do que já era outra coisa', () => {
    for (const [t, tema] of [['quem está devendo?', 'deve'], ['resumo do dia', undefined], ['quem é o próximo?', undefined], ['próximo horário livre da Dra. Marina', 'livre'], ['quanto entrou hoje', 'entrou'], ['posso passar a Nair para amanhã?', undefined], ['posso dar desconto para a Nair?', undefined], ['quem tem alergia?', undefined], ['quem vem amanhã?', 'quem_vem'], ['última consulta do dia', 'atendidos'], ['receita amoxicilina 500 para a Nair', undefined], ['marca a Nair amanhã às 15h', undefined], ['atestado de 2 dias para a Nair', undefined]] as const) {
      const p = entende(t, HOJE);
      expect(p?.remedio ?? p?.pessoa, t).toBeUndefined();
      if (tema) expect(p?.tema, t).toBe(tema);
    }
  });
});
