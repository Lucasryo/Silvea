import { describe, expect, it } from 'vitest';
import { primeiroDia } from './montado';
import { cabeNo, completa, dita, falta, opcoes, PERGUNTAS, planoPara, sabida, type Respostas } from './respostas';

const r = (com: Respostas['com'], recebe: Respostas['recebe'], vem: Respostas['vem']): Respostas => ({ com, recebe, vem });
const P = [{ id: 'um', ate: 1, preco: 10 }, { id: 'poucos', ate: 3, preco: 20 }, { id: 'muitos', ate: null, preco: 30 }];

describe('as três respostas', () => {
  it('são três toques, e a frase acompanha quem trabalha', () => {
    expect(falta(r(null, null, null))).toBe('com');
    expect(falta(r('sozinho', 'particular', null))).toBe('vem');
    expect(completa(r('sozinho', 'particular', 'agora'))).toBe(true);
    expect(PERGUNTAS.map((p) => dita(p.q, r('sozinho', 'os_dois', 'agora')))).toEqual(['trabalho só eu', 'atendo particular e convênio', 'começo agora']);
    expect(PERGUNTAS.map((p) => dita(p.q, r('secretaria', 'convenio', 'sistema')))).toEqual(['trabalhamos eu e uma secretária', 'atendemos por convênio', 'viemos de outro sistema']);
  });
  it('médico com secretária entra no menor plano de equipe, e a escolha que já serve fica', () => {
    expect(planoPara(P, 'secretaria', P[0]!, true)?.id).toBe('poucos');
    expect(planoPara(P, 'equipe', P[2]!, true)?.id).toBe('muitos');
    expect(planoPara(P, 'sozinho', P[1]!, false)?.id).toBe('um');
    expect(planoPara(P.slice(0, 1), 'equipe', P[0]!, true)?.id, 'sem plano que sirva, não troca').toBe('um');
  });
  it('o plano não muda o que a pessoa disse', () => {
    expect(planoPara(P, 'sozinho', P[1]!, true)?.id, 'escolheu o maior e trabalha só: os dois ficam').toBe('poucos');
    expect(sabida(r('sozinho', null, null), false).com).toBe('sozinho');
    expect(cabeNo(P[0]!, 'secretaria'), 'aqui a tela avisa, e quem muda a resposta é a pessoa').toBe(false);
    expect([cabeNo(P[0]!, 'sozinho'), cabeNo(P[1]!, 'secretaria'), cabeNo(P[0]!, null)]).toEqual([true, true, true]);
  });
  it('o que o plano já diz não se pergunta', () => {
    expect(sabida(r(null, null, null), true).com).toBe('sozinho');
    expect(opcoes(PERGUNTAS[0]!, true).map((o) => o.v)).toEqual(['sozinho']);
    expect(opcoes(PERGUNTAS[0]!, false)).toHaveLength(3);
  });
  it('quem não atende convênio nunca lê convênio no primeiro dia', () => {
    expect(primeiroDia(r('sozinho', 'particular', 'agora')).join()).not.toMatch(/conv/i);
    expect(primeiroDia(r('sozinho', 'convenio', 'sistema'))).toEqual(['Trazer os seus pacientes', 'O seu horário', 'Quanto custa', 'Os seus convênios', 'O primeiro horário marcado']);
  });
});
