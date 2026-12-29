import { describe, expect, it } from 'vitest';
import { antesDaHora, arredonda, comum, buracos, cruza, falaFechado, fechados, foraDoExpediente, leHora, livres, naRegua, naSala, ondeCabe, passos, primeiroLivre, proximo, raias, regua } from './grade';

describe('a hora escrita à mão', () => {
  it.each([['9', 540], ['930', 570], ['0930', 570], ['9:30', 570], ['9h', 540], ['9h30', 570], ['14.15', 855], ['23:59', 1439]])('%s', (t, m) => expect(leHora(t)).toBe(m));
  it.each(['', 'abc', '24:00', '9:75', '9:3:1'])('não aceita "%s"', (t) => expect(leHora(t)).toBeNull());
});

it('o que duas agendas têm em comum', () => {
  expect(comum([{ de: 480, ate: 720 }, { de: 780, ate: 1080 }], [{ de: 540, ate: 840 }])).toEqual([{ de: 540, ate: 720 }, { de: 780, ate: 840 }]);
});

describe('o que é do dia', () => {
  const [hoje, f] = ['2026-12-21', 'America/Sao_Paulo'];
  const agora = Date.parse('2026-12-21T13:20:00Z');
  it('só se faz no dia, e a falta antes da hora pergunta', () => {
    expect(antesDaHora({ inicio: '2026-12-22T13:00:00Z' }, agora, hoje, f)).toBe('dia');
    expect(antesDaHora({ inicio: '2026-12-21T18:00:00Z' }, agora, hoje, f)).toBe('hora');
    expect(antesDaHora({ inicio: '2026-12-21T12:00:00Z' }, agora, hoje, f)).toBe('');
  });
  it('horário que ainda vem não oferece chegada nem falta', () => {
    const p = (futuro: boolean): string => JSON.stringify(passos('marcado', true, futuro));
    expect(p(false)).toContain('chegou');
    expect(p(true)).not.toMatch(/chegou|faltou|atendimento/);
  });
  it('no dia, o botão grande de quem não confirmou é a chegada', () => {
    expect(proximo('marcado', false)).toEqual(['chegou', 'Chegou']);
    expect(proximo('confirmado', false)).toEqual(['chegou', 'Chegou']);
  });
  it('antes do dia, confirmar diz que a pessoa vem, e nunca que está presente', () => {
    expect(proximo('marcado', true)).toEqual(['confirmado', 'Confirmou que vem']);
    expect(proximo('marcado', true)![1]).not.toMatch(/presença|chegou/i);
  });
});

describe('raias', () => {
  it('sozinho usa a largura toda', () => {
    expect(raias([{ id: 'a', de: 0, ate: 30 }]).get('a')).toEqual({ raia: 0, de: 1 });
  });
  it('divide só quem se cruza e reaproveita a raia que vagou', () => {
    const r = raias([
      { id: 'a', de: 600, ate: 660 },
      { id: 'b', de: 610, ate: 625 },
      { id: 'c', de: 630, ate: 650 },
      { id: 'd', de: 660, ate: 700 },
    ]);
    expect(r.get('a')).toEqual({ raia: 0, de: 2 });
    expect(r.get('b')).toEqual({ raia: 1, de: 2 });
    expect(r.get('c')).toEqual({ raia: 1, de: 2 });
    expect(r.get('d')).toEqual({ raia: 0, de: 1 });
  });
});

describe('falaFechado', () => {
  const f = 'America/Sao_Paulo';
  it('o feriado é o dia todo, e a reunião tem hora', () => {
    expect(falaFechado({ inicio: '2026-12-25T03:00:00Z', fim: '2026-12-26T03:00:00Z' }, f)).toBe('O dia todo');
    expect(falaFechado({ inicio: '2026-12-21T13:00:00Z', fim: '2026-12-21T14:30:00Z' }, f)).toBe('Das 10:00 às 11:30');
  });
  it('o recesso diz os dois dias', () => {
    expect(falaFechado({ inicio: '2026-12-24T03:00:00Z', fim: '2027-01-03T03:00:00Z' }, f)).toBe('De 24/12 a 02/01');
  });
});

describe('ondeCabe', () => {
  const natal = { de: 480, ate: 1080 };
  it('sem ninguém marcado, o nome fica no alto e o fechado inteiro responde', () => {
    expect(ondeCabe(natal, [], 40)).toEqual(natal);
  });
  it('com gente por cima, desce para o primeiro pedaço em que cabe', () => {
    expect(ondeCabe(natal, [{ de: 480, ate: 540 }, { de: 560, ate: 600 }], 40)).toEqual({ de: 600, ate: 1080 });
  });
  it('a reunião curta continua com o botão dela', () => {
    expect(ondeCabe({ de: 600, ate: 615 }, [{ de: 540, ate: 600 }], 40)).toEqual({ de: 600, ate: 615 });
  });
  it('dia tomado de ponta a ponta não mostra nome por baixo de ninguém', () => {
    expect(ondeCabe(natal, [{ de: 480, ate: 1070 }], 40)).toBeNull();
  });
});

describe('naRegua', () => {
  const r = { de: 480, ate: 1080 };
  it('o feriado de dia inteiro fica do tamanho da grade, nunca fora dela', () => {
    expect(naRegua({ de: 0, ate: 1440 }, r)).toEqual(r);
    expect(naRegua({ de: 0, ate: 540 }, r)).toEqual({ de: 480, ate: 540 });
    expect(naRegua({ de: 600, ate: 660 }, r)).toEqual({ de: 600, ate: 660 });
  });
  it('o que está todo fora da régua não se desenha', () => {
    expect(naRegua({ de: 0, ate: 480 }, r)).toBeNull();
    expect(naRegua({ de: 1200, ate: 1440 }, r)).toBeNull();
  });
});

describe('livres', () => {
  const dia = [{ de: 480, ate: 720 }, { de: 840, ate: 1080 }];
  it('tira o ocupado das duas metades do dia', () => {
    expect(livres(dia, [{ de: 495, ate: 540 }, { de: 700, ate: 860 }])).toEqual([
      { de: 480, ate: 495 }, { de: 540, ate: 700 }, { de: 860, ate: 1080 },
    ]);
  });
  it('aguenta ocupação sobreposta por encaixe', () => {
    expect(livres([{ de: 480, ate: 600 }], [{ de: 480, ate: 560 }, { de: 500, ate: 520 }])).toEqual([{ de: 560, ate: 600 }]);
  });
  it('dia cheio não tem vaga', () => {
    expect(livres([{ de: 480, ate: 600 }], [{ de: 400, ate: 700 }])).toEqual([]);
  });
  it('acha a primeira que cabe, já arredondada', () => {
    const v = livres(dia, [{ de: 480, ate: 614 }]);
    expect(primeiroLivre(v, 45, 0)).toBe(615);
    expect(primeiroLivre(v, 45, 690)).toBe(840);
    expect(primeiroLivre(v, 600)).toBeNull();
  });
  it('buraco pequeno demais não conta', () => {
    expect(buracos([{ de: 600, ate: 640 }, { de: 700, ate: 800 }], 620)).toEqual([{ de: 700, ate: 800 }]);
  });
});

describe('régua', () => {
  it('estica até a hora cheia', () => {
    expect(regua([{ de: 495, ate: 1010 }])).toEqual({ de: 480, ate: 1020 });
    expect(regua([])).toEqual({ de: 480, ate: 1080 });
  });
  it('chama de almoço só o intervalo do meio', () => {
    expect(fechados([{ de: 480, ate: 720 }, { de: 840, ate: 1020 }], { de: 480, ate: 1080 })).toEqual([
      { de: 720, ate: 840, nome: 'Almoço' }, { de: 1020, ate: 1080, nome: 'Fechado' },
    ]);
    expect(fechados([], { de: 480, ate: 1080 })[0]?.nome).toBe('Não atende');
  });
  it('encostar não é cruzar', () => {
    expect(cruza({ de: 0, ate: 30 }, { de: 30, ate: 60 })).toBe(false);
    expect(arredonda(607)).toBe(600);
    expect(arredonda(608)).toBe(615);
  });
});

describe('fora do expediente', () => {
  const dia = [{ de: 840, ate: 1080 }, { de: 480, ate: 720 }];
  const f = (de: number, ate: number) => foraDoExpediente(dia, { de, ate }, 'na terça');
  it('cala quando cabe', () => {
    expect(f(480, 510)).toBe('');
    expect(f(1050, 1080)).toBe('');
  });
  it('diz se é cedo, tarde ou no intervalo', () => {
    expect(f(450, 480)).toBe('Começa às 07:30, e o expediente na terça abre às 08:00.');
    expect(f(1065, 1095)).toBe('Vai até as 18:15, e o expediente na terça fecha às 18:00.');
    expect(f(710, 740)).toBe('Cai no intervalo na terça, das 12:00 às 14:00.');
  });
  it('diz quando a pessoa não atende no dia', () => {
    expect(foraDoExpediente([], { de: 600, ate: 630 }, 'no domingo')).toBe('Não atende no domingo.');
  });
});

it('a sala tomada por outra pessoa aparece antes de mudar', () => {
  const c = (id: string, sala_id: string | null, h: number, situacao: 'marcado' | 'cancelado' = 'marcado') => ({ id, sala_id, situacao, inicio: `2026-12-21T${h}:00:00Z`, fim: `2026-12-21T${h}:30:00Z` });
  const l = [c('a', 's1', 13), c('b', 's1', 14, 'cancelado'), c('d', null, 15)];
  const ve = (sala: string | null, h: number, menos = 'x') => naSala(l, sala, `2026-12-21T${h}:15:00Z`, `2026-12-21T${h}:45:00Z`, menos)?.id ?? null;
  expect([ve('s1', 13), ve('s2', 13), ve(null, 13), ve('s1', 14), ve('s1', 13, 'a')]).toEqual(['a', null, null, null, null]);
  expect(naSala(l, 's1', '2026-12-21T13:30:00Z', '2026-12-21T14:00:00Z', 'x')).toBeNull();
});
