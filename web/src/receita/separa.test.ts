import { beforeAll, describe, expect, it } from 'vitest';
import { leRemedios, remediosDitos } from '../atendimento/le';
import { entende } from '../faz/entende';
import { medica } from '../faz/contextos';
import { aprende, doTexto, outroDentro, prontos, separaDele } from './separa';

beforeAll(() => prontos());
const diz = (l: { nome: string; como: string }[]): string[] => l.map((x) => `${x.nome} {${x.como}}`);

/** A frase de quem prescreve e os itens que ela tem de virar. Depois de `?`, o nome que fica para a pessoa decidir. */
const CERTO: [string, string[]][] = [
  // Dois remédios ligados por "e".
  ['Prescrevo clonazepam 2 mg à noite por 30 dias e amoxicilina 500 mg de 8 em 8 horas por 7 dias', ['clonazepam 2 mg {à noite por 30 dias}', 'amoxicilina 500 mg {de 8 em 8 horas por 7 dias}']],
  ['Prescrevo dipirona 500 mg de 6 em 6 horas e amoxicilina 500 mg de 8 em 8 horas por 7 dias.', ['dipirona 500 mg {de 6 em 6 horas}', 'amoxicilina 500 mg {de 8 em 8 horas por 7 dias}']],
  ['dipirona 500 mg de 6 em 6 horas e amoxicilina 500 mg de 8 em 8 horas por 7 dias', ['dipirona 500 mg {de 6 em 6 horas}', 'amoxicilina 500 mg {de 8 em 8 horas por 7 dias}']],
  ['Prescrevo amoxicilina e dipirona', ['amoxicilina {}', 'dipirona {}']],
  ['Prescrevo amoxicilina e dipirona por 7 dias', ['amoxicilina {}', 'dipirona {por 7 dias}']],
  ['Inicio enalapril 10 mg 1 cp 12/12h e inicio sinvastatina 20 mg à noite', ['enalapril 10 mg {1 comprimido de 12 em 12 horas}', 'sinvastatina 20 mg {à noite}']],
  ['Prescrevo metformina 850 mg no almoço e no jantar e glicazida 30 mg pela manhã', ['metformina 850 mg {no almoço e no jantar}', 'glicazida 30 mg {pela manhã}']],
  // Vírgula.
  ['Prescrevo amoxicilina 500 mg 8/8h 7 dias, ibuprofeno 600 mg 12/12h 3 dias', ['amoxicilina 500 mg {de 8 em 8 horas 7 dias}', 'ibuprofeno 600 mg {de 12 em 12 horas 3 dias}']],
  ['CD: sinvastatina 20 mg à noite, AAS 100 mg no almoço', ['sinvastatina 20 mg {à noite}', 'AAS 100 mg {no almoço}']],
  ['Prescrevo dipirona 1 g de 6 em 6 horas, omeprazol 20 mg em jejum', ['dipirona 1 g {de 6 em 6 horas}', 'omeprazol 20 mg {em jejum}']],
  ['Prescrevo losartana 50 mg, 1 comprimido à noite, e anlodipino 5 mg, 1 comprimido de manhã', ['losartana 50 mg {1 comprimido à noite}', 'anlodipino 5 mg {1 comprimido de manhã}']],
  ['Prescrevo azitromicina 500 mg 1x ao dia por 5 dias, prednisona 20 mg pela manhã por 5 dias e dipirona 1 g se dor', ['azitromicina 500 mg {1 vez por dia por 5 dias}', 'prednisona 20 mg {pela manhã por 5 dias}', 'dipirona 1 g {se dor}']],
  // "Mais", "+", "associado a", "com".
  ['Prescrevo prednisona 20 mg pela manhã por 5 dias + loratadina 10 mg à noite', ['prednisona 20 mg {pela manhã por 5 dias}', 'loratadina 10 mg {à noite}']],
  ['Prescrevo paracetamol 750 mg de 6/6h mais ibuprofeno 400 mg de 8/8h', ['paracetamol 750 mg {de 6 em 6 horas}', 'ibuprofeno 400 mg {de 8 em 8 horas}']],
  ['Prescrevo claritromicina 500 mg de 12 em 12 horas por 14 dias associada a omeprazol 20 mg de 12 em 12 horas', ['claritromicina 500 mg {de 12 em 12 horas por 14 dias}', 'omeprazol 20 mg {de 12 em 12 horas}']],
  ['Prescrevo naproxeno 500 mg 12/12h por 5 dias junto com pantoprazol 40 mg em jejum', ['naproxeno 500 mg {de 12 em 12 horas por 5 dias}', 'pantoprazol 40 mg {em jejum}']],
  ['Prescrevo prednisona 40 mg pela manhã com omeprazol 20 mg em jejum', ['prednisona 40 mg {pela manhã}', 'omeprazol 20 mg {em jejum}']],
  ['Prescrevo dipirona 500 mg 6/6h, além de loratadina 10 mg à noite', ['dipirona 500 mg {de 6 em 6 horas}', 'loratadina 10 mg {à noite}']],
  // Lista em linhas.
  ['Prescrevo:\n- dipirona 500 mg 6/6h\n- omeprazol 20 mg em jejum', ['dipirona 500 mg {de 6 em 6 horas}', 'omeprazol 20 mg {em jejum}']],
  ['Receita:\n1) Amoxicilina 500 mg de 8/8h por 7 dias\n2) Dipirona 1 g se dor', ['Amoxicilina 500 mg {de 8 em 8 horas por 7 dias}', 'Dipirona 1 g {se dor}']],
  ['Prescrevo: amoxicilina 500 mg 8/8h por 7 dias; dipirona 500 mg 6/6h se febre', ['amoxicilina 500 mg {de 8 em 8 horas por 7 dias}', 'dipirona 500 mg {de 6 em 6 horas se febre}']],
  ['Conduta:\n• Losartana 50 mg à noite\n• Hidroclorotiazida 25 mg pela manhã', ['Losartana 50 mg {à noite}', 'Hidroclorotiazida 25 mg {pela manhã}']],
  // Marca.
  ['Prescrevo Rivotril 2 mg à noite por 30 dias e Novalgina 1 g de 6 em 6 horas', ['Rivotril 2 mg {à noite por 30 dias}', 'Novalgina 1 g {de 6 em 6 horas}']],
  ['Prescrevo Clavulin 875 mg 12/12h por 7 dias, Tylenol 750 mg se febre', ['Clavulin 875 mg {de 12 em 12 horas por 7 dias}', 'Tylenol 750 mg {se febre}']],
  ['Prescrevo Keflex 500 mg de 6 em 6 horas por 7 dias e Dorflex se dor', ['Keflex 500 mg {de 6 em 6 horas por 7 dias}', 'Dorflex {se dor}']],
  ['Prescrevo Fulanol 30 mg à noite e Beltranil 5 mg de manhã', ['Fulanol 30 mg {à noite}', 'Beltranil 5 mg {de manhã}']],
  ['Prescrevo Fulanol 1 comprimido à noite e Beltranil 1 cápsula de manhã', ['Fulanol {1 comprimido à noite}', 'Beltranil {1 cápsula de manhã}']],
  // Nome composto é um remédio só.
  ['Prescrevo amoxicilina com clavulanato 875 mg de 12 em 12 horas por 7 dias', ['amoxicilina com clavulanato 875 mg {de 12 em 12 horas por 7 dias}']],
  ['Prescrevo amoxicilina + clavulanato 875/125 mg 12/12h 7 dias e dipirona 1 g 6/6h', ['amoxicilina + clavulanato 875/125 mg {de 12 em 12 horas 7 dias}', 'dipirona 1 g {de 6 em 6 horas}']],
  ['Prescrevo amoxicilina e clavulanato 875 mg de 12 em 12 horas', ['amoxicilina e clavulanato 875 mg {de 12 em 12 horas}']],
  ['Prescrevo sulfametoxazol 800 mg + trimetoprima 160 mg de 12 em 12 horas por 3 dias', ['sulfametoxazol 800 mg + trimetoprima 160 mg {de 12 em 12 horas por 3 dias}']],
  ['Prescrevo losartana com hidroclorotiazida 50/12,5 mg pela manhã e sinvastatina 20 mg à noite', ['losartana com hidroclorotiazida 50/12,5 mg {pela manhã}', 'sinvastatina 20 mg {à noite}']],
  ['Prescrevo paracetamol com codeína 30 mg de 6/6h se dor', ['paracetamol com codeína 30 mg {de 6 em 6 horas se dor}']],
  ['Prescrevo losartana 50 mg à noite e hidroclorotiazida 25 mg de manhã', ['losartana 50 mg {à noite}', 'hidroclorotiazida 25 mg {de manhã}']],
  ['Prescrevo ácido acetilsalicílico 100 mg no almoço e ácido fólico 5 mg de manhã', ['ácido acetilsalicílico 100 mg {no almoço}', 'ácido fólico 5 mg {de manhã}']],
  ['Prescrevo cloridrato de metformina 500 mg no jantar e maleato de enalapril 10 mg 12/12h', ['cloridrato de metformina 500 mg {no jantar}', 'maleato de enalapril 10 mg {de 12 em 12 horas}']],
  ['Prescrevo vitamina D 1.000 UI por dia e vitamina B12 1 cp por dia', ['vitamina D 1.000 UI {por dia}', 'vitamina B12 {1 comprimido por dia}']],
  ['Prescrevo Buscopan composto 20 gotas de 8/8h e simeticona 40 gotas de 8/8h', ['Buscopan composto {20 gotas de 8 em 8 horas}', 'simeticona {40 gotas de 8 em 8 horas}']],
  // Negado, suspenso, mantido ou contado no meio.
  ['Prescrevo captopril 25 mg de 8 em 8 horas, suspendo losartana, e sinvastatina 20 mg à noite por 30 dias', ['captopril 25 mg {de 8 em 8 horas}', '? sinvastatina']],
  ['Suspendo losartana e inicio valsartana 80 mg à noite', ['valsartana 80 mg {à noite}']],
  ['Suspender losartana e iniciar valsartana 80 mg à noite', ['valsartana 80 mg {à noite}']],
  ['Mantenho losartana 50 mg 1x ao dia e inicio anlodipino 5 mg à noite', ['anlodipino 5 mg {à noite}']],
  ['Prescrevo anlodipino 5 mg à noite e suspendo losartana 50 mg', ['anlodipino 5 mg {à noite}']],
  ['Não renovo losartana 50 mg, prescrevo captopril 25 mg', ['captopril 25 mg {}']],
  ['Prescrevo amoxicilina 500 mg 8/8h por 7 dias, não dou ibuprofeno', ['amoxicilina 500 mg {de 8 em 8 horas por 7 dias}']],
  ['Usava omeprazol 20 mg em jejum e prescrevo pantoprazol 40 mg em jejum', ['pantoprazol 40 mg {em jejum}']],
  ['Prescrevo amoxicilina 500 mg 8/8h por 7 dias, se não melhorar trocar por azitromicina 500 mg', ['amoxicilina 500 mg {de 8 em 8 horas por 7 dias}']],
  ['Troco losartana por valsartana 80 mg 1x ao dia por 30 dias', ['? valsartana']],
  ['Nega alergia a dipirona, prescrevo dipirona 500 mg de 6 em 6 horas se dor e loratadina 10 mg à noite', ['dipirona 500 mg {de 6 em 6 horas se dor}', 'loratadina 10 mg {à noite}']],
  // O que parece outro remédio e é jeito de tomar.
  ['Prescrevo metformina 850 mg no café e 500 mg no jantar', ['metformina 850 mg {no café e 500 mg no jantar}']],
  ['Prescrevo prednisona 20 mg por 5 dias e 10 mg por 5 dias', ['prednisona 20 mg {por 5 dias e 10 mg por 5 dias}']],
  ['Prescrevo levotiroxina 50 mcg em jejum, 1 hora antes do omeprazol', ['levotiroxina 50 mcg {em jejum, 1 hora antes do omeprazol}']],
  ['Prescrevo dipirona 500 mg de 6 em 6 horas se dor, não passar de 4 por dia, e repouso', ['dipirona 500 mg {de 6 em 6 horas se dor, não passar de 4 por dia, e repouso}']],
  ['Prescrevo ibuprofeno 400 mg de 8 em 8 horas com 200 ml de água e com comida', ['ibuprofeno 400 mg {de 8 em 8 horas com 200 ml de água e com comida}']],
  // Outras decisões na mesma frase.
  ['Prescrevo dipirona 500 mg 6/6h por 3 dias, amoxicilina 500 mg 8/8h por 7 dias, solicito hemograma e retorno em 7 dias', ['dipirona 500 mg {de 6 em 6 horas por 3 dias}', 'amoxicilina 500 mg {de 8 em 8 horas por 7 dias}']],
  ['Prescrevo fisioterapia e dipirona 500 mg de 6 em 6 horas', ['dipirona 500 mg {de 6 em 6 horas}']],
  // Quantidade antes do nome.
  ['Prescrevo 1 comprimido de losartana 50 mg à noite e 20 gotas de dipirona de 6 em 6 horas', ['losartana 50 mg {1 comprimido à noite}', 'dipirona {20 gotas de 6 em 6 horas}']],
  ['Paracetamol 750 mg de 6 em 6 horas e dipirona 1.000 mg de 6 em 6 horas', ['Paracetamol 750 mg {de 6 em 6 horas}', 'dipirona 1.000 mg {de 6 em 6 horas}']],
];

describe('uma frase, vários remédios', () => {
  it.each(CERTO)('%s', (frase, certo) => {
    const l = leRemedios(frase);
    expect([...diz(l.itens), ...l.duvida.map((x) => `? ${x}`)]).toEqual(certo);
  });
  it('a frase que a consulta guarda vira o mesmo item quando é lida de novo', () => {
    for (const [frase, certo] of CERTO) {
      expect(diz(remediosDitos(frase).map((x) => doTexto(x)!)), frase).toEqual(certo.filter((x) => !x.startsWith('?')));
    }
  });
  /** O pedido do Assistente já é receita: as mesmas frases, sem o verbo, separam igual. */
  it.each([
    ['receita pra nair: clonazepam 2 mg à noite por 30 dias e amoxicilina 500 mg de 8 em 8 horas por 7 dias', ['Clonazepam 2 mg {à noite por 30 dias}', 'Amoxicilina 500 mg {de 8 em 8 horas por 7 dias}']],
    ['amoxicilina 500 8/8 por 7 dias e dipirona 1 cp 8/8 se dor pra nair', ['Amoxicilina 500 {de 8 em 8 horas por 7 dias}', 'Dipirona {1 comprimido de 8 em 8 horas se dor}']],
    ['receita prednisona 20 mg pela manhã por 5 dias + loratadina 10 mg à noite para a Nair', ['Prednisona 20 mg {pela manhã por 5 dias}', 'Loratadina 10 mg {à noite}']],
    ['receita amoxicilina com clavulanato 875 mg de 12/12h por 7 dias associada a dipirona 1 g se dor pra Nair', ['Amoxicilina com clavulanato 875 mg {de 12 em 12 horas por 7 dias}', 'Dipirona 1 g {se dor}']],
    ['receita sinvastatina 20 mg à noite, AAS 100 mg no almoço pra Nair', ['Sinvastatina 20 mg {à noite}', 'AAS 100 mg {no almoço}']],
  ] as [string, string[]][])('no Assistente: %s', (frase, certo) => {
    const p = entende(frase, medica).passos[0]!;
    expect(p.faz).toBe('receita');
    expect(diz(p.remedios ?? [])).toEqual(certo);
  });
});

describe('a segunda trava: o remédio que ficou dentro do outro', () => {
  const item = (nome: string, instrucao: string): { nome: string; instrucao: string } => ({ nome, instrucao });
  it.each([
    ['clonazepam 2 mg', 'à noite por 30 dias e amoxicilina 500 mg de 8 em 8 horas por 7 dias', 'amoxicilina 500 mg'],
    ['Dipirona 500 mg', '1 comprimido ou paracetamol se dor', 'paracetamol'],
    ['Dipirona 500 mg', '1 comprimido de 6 em 6 horas + rivotril 2 mg à noite', 'rivotril 2 mg'],
    ['Dipirona 500 mg', '1 comprimido de 6 em 6 horas e fulanol 30 mg à noite', 'fulanol 30 mg'],
    ['Losartana 50 mg', '1 comprimido à noite com sulfato ferroso 40 mg', 'sulfato ferroso 40 mg'],
    ['Losartana 50 mg', 'Suspender a dipirona. Paracetamol se dor', 'Paracetamol'],
  ])('%s { %s } tem outro: %s', (nome, como, outro) => {
    expect(outroDentro(item(nome, como))?.nome).toBe(outro);
  });
  it.each([
    ['Dipirona 500 mg', '1 comprimido de 6 em 6 horas. Dipirona só se dor'],
    ['Levotiroxina 50 mcg', '1 comprimido em jejum, 1 hora antes do omeprazol'],
    ['Ciprofloxacino 500 mg', '1 comprimido de 12 em 12 horas, não tomar junto com cálcio ou zinco'],
    ['Ibuprofeno 400 mg', '1 comprimido com 200 ml de água, não usar junto com AAS'],
    ['Prednisona 20 mg', '2 comprimidos por 5 dias, depois 10 mg por 5 dias'],
    ['Amoxicilina com clavulanato 875 mg', '1 comprimido de 12 em 12 horas'],
    ['Insulina humana', '10 UI antes do café'],
    // Fala de outro remédio sem mandar tomar: o servidor pergunta, e a pessoa confirma.
    ['Amoxicilina 500 mg', '1 cápsula de 8 em 8 horas. Suspender a dipirona'],
    ['Amoxicilina 500 mg', '1 cápsula de 8 em 8 horas, no lugar da azitromicina 500 mg'],
    ['Amoxicilina 500 mg', '1 cápsula de 8 em 8 horas, junto com o omeprazol'],
  ])('%s { %s } é só ele', (nome, como) => {
    expect(outroDentro(item(nome, como))).toBeNull();
  });
  it('separar deixa cada um com o que é seu', () => {
    expect(separaDele(item('Clonazepam 2 mg', 'à noite por 30 dias e amoxicilina 500 mg de 8 em 8 horas por 7 dias'))).toEqual({ fica: 'à noite por 30 dias', sai: { nome: 'amoxicilina 500 mg', como: 'de 8 em 8 horas por 7 dias' } });
    expect(separaDele(item('Dipirona 500 mg', '1 comprimido ou paracetamol se dor'))).toEqual({ fica: '1 comprimido', sai: { nome: 'paracetamol', como: 'se dor' } });
  });
  it('sem a lista de nomes, o que tem dose ainda separa', () => {
    aprende('', '', '');
    try {
      expect(diz(leRemedios('Prescrevo clonazepam 2 mg à noite e amoxicilina 500 mg de 8 em 8 horas').itens)).toHaveLength(2);
    } finally {
      void prontos(true);
    }
  });
});
