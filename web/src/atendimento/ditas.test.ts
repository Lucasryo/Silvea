import { beforeAll, describe, expect, it, vi } from 'vitest';
import { prontos } from '../receita/separa';
import { ficouPorFazer } from './depois';
import { doOutro, lembra, naoEhDele } from './ditas';
import { alergiasDitas } from './le';

/** A alergia escrita na consulta que a ficha ainda não tem: é dela que a receita depende. */
beforeAll(() => prontos());
const tem = (t: string, ficha: string[] = []): string[] => alergiasDitas(t, ficha).tem.map((x) => x.toLowerCase());

describe('a alergia que o texto diz', () => {
  it.each([
    ['Alérgica a penicilina. Amoxicilina 500 mg 1 cp de 8 em 8 horas por 7 dias.', ['penicilina']],
    ['Refere alergia a dipirona e AAS.', ['dipirona', 'aas']],
    ['Paciente tem alergia à sulfa.', ['sulfa']],
    ['Alergias: penicilina, dipirona', ['penicilina', 'dipirona']],
  ])('%s', (t, quais) => expect(tem(t)).toEqual(quais));
  it('a que já está na ficha não volta', () => expect(tem('Alérgica a penicilina e a dipirona.', ['Penicilina'])).toEqual(['dipirona']));
  it('dita pela mãe, é de quem está ali; a da mãe é da família, e ninguém pergunta', () => {
    for (const t of ['Mãe refere alergia a penicilina.', 'Mãe informa que tem alergia a penicilina.', 'Filha alérgica a penicilina.', 'Mãe hipertensa, paciente com alergia a penicilina.']) expect(tem(t), t).toEqual(['penicilina']);
    for (const t of ['Mãe com alergia a penicilina.', 'Irmã é alérgica a penicilina.', 'História familiar de alergia a penicilina.', 'Alergia a penicilina na família.', 'Alergia a penicilina do pai.']) expect(tem(t), t).toEqual([]);
  });
  it('negar é a outra resposta, e nunca junto de uma alergia dita', () => {
    expect(alergiasDitas('Nega alergias. Dor de garganta.')).toEqual({ tem: [], nega: true });
    expect(alergiasDitas('Sem alergias medicamentosas.')).toEqual({ tem: [], nega: true });
    expect(alergiasDitas('Alérgica a penicilina, nega outras alergias.')).toMatchObject({ nega: false });
    expect(alergiasDitas('Dor de garganta há dois dias.')).toEqual({ tem: [], nega: false });
  });
  it('dita que é de outro, vale só para aquele paciente', () => {
    naoEhDele('nair', 'Penicilina');
    expect([doOutro('nair', 'penicilina'), doOutro('caio', 'penicilina')]).toEqual([true, false]);
  });
  it('a resposta guardada volta com a consulta, pedida uma vez só; sem rede, tenta de novo', async () => {
    const f = vi.fn(async () => new Response('{}', { status: 500 }));
    vi.stubGlobal('fetch', f);
    await lembra('teresa', 'a1');
    expect(doOutro('teresa', 'Novalgina')).toBe(false);
    f.mockImplementation(async () => new Response(JSON.stringify({ citados: [], alergias: [], respondidas: ['novalgina'] }), { headers: { 'content-type': 'application/json' } }));
    await lembra('teresa', 'a1');
    await lembra('teresa', 'a1');
    expect(doOutro('teresa', 'Novalgina')).toBe(true);
    expect(f).toHaveBeenCalledTimes(2);
    vi.unstubAllGlobals();
  });
});

describe('o que a consulta encerrada ainda deve', () => {
  const x = (tipo: string, feito = false) => ({ tipo, feito });
  const papel = (y: { tipo: string }): boolean => y.tipo === 'atestado';
  it('atestado e retorno escritos e não feitos continuam na tela', () => {
    expect(ficouPorFazer([x('atestado'), x('retorno'), x('receita'), x('alergia')], 'Atestado de 2 dias. Retorno em 15 dias.', papel, () => false).map((y) => y.tipo)).toEqual(['atestado', 'retorno']);
  });
  it('some o que foi feito, o retorno já escrito pela janela e o que já tem horário', () => {
    expect(ficouPorFazer([x('atestado', true), x('retorno')], 'Retorno marcado para 05/01.', papel, () => false)).toEqual([]);
    expect(ficouPorFazer([x('retorno')], 'Retorno em 15 dias.', papel, () => true)).toEqual([]);
  });
});
