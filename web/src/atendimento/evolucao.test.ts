import { describe, expect, it, vi } from 'vitest';
import { diferenca, junta } from './conflito';
import { barraEm, blocos, conteudo, faltas, jaEsta, juntaParte, lacunas, pedacos, poeParte, proximaLacuna, vazia } from './evolucao';
import { entende, leRemedios, remediosDitos } from './le';

const T = 'Queixa\nDor lombar voltou.\n\nExame\nPalpação lombar: ___\n\nConduta\nPeço radiografia lombar.\nRetorno em 30 dias.\n\nOrientações\n';

describe('partes', () => {
  it('separa pelos títulos e leva o solto para a queixa', () => {
    const c = conteudo('Veio com dor\n' + T);
    expect(c.queixa).toBe('Veio com dor\nDor lombar voltou.');
    expect(c.conduta).toBe('Peço radiografia lombar.\nRetorno em 30 dias.');
    expect(c.orienta).toBe('');
  });
  it('título no meio da frase não abre parte', () => {
    expect(conteudo('Queixa\nExame de sangue ok').exame).toBe('');
  });
  it('trocar uma parte não mexe nas outras', () => {
    const n = poeParte(T, 'exame', 'Normal.');
    expect(conteudo(n)).toEqual({ ...conteudo(T), exame: 'Normal.' });
    expect(conteudo(juntaParte(T, 'orienta', 'Caminhar.')).orienta).toBe('Caminhar.');
    expect(conteudo(poeParte('', 'conduta', 'x')).conduta).toBe('x');
  });
});

describe('texto livre', () => {
  it('cresce embaixo, sem ganhar título', () => {
    expect(juntaParte('', 'orienta', 'Retorno em 30 dias.')).toBe('Retorno em 30 dias.');
    expect(juntaParte('Dor lombar.', 'orienta', 'Retorno em 30 dias.')).toBe('Dor lombar.\nRetorno em 30 dias.');
  });
  it('lê num bloco só, e o texto antigo em partes', () => {
    expect(blocos('Dor lombar.\n\nRepouso.')).toEqual([{ k: 'queixa', nome: '', t: 'Dor lombar.\n\nRepouso.' }]);
    expect(blocos(T).map((b) => b.nome)).toEqual(['Queixa', 'Exame', 'Conduta']);
    expect(blocos('')).toEqual([]);
  });
  it('só os títulos é folha vazia', () => {
    expect(vazia('Queixa\n\n\nExame\n\n\nConduta\n\n\nOrientações\n')).toBe(true);
    expect(vazia('Repouso')).toBe(false);
  });
  it('acha o remédio escrito sem verbo, e não o que ela já toma', () => {
    const t = 'Dor de garganta há dois dias.\nIbuprofeno 400 mg de 8 em 8 horas por 5 dias.';
    expect(entende(t).map((x) => x.texto)).toEqual(['Ibuprofeno 400 mg']);
    expect(remediosDitos(t)).toEqual(['Ibuprofeno 400 mg de 8 em 8 horas por 5 dias']);
    expect(remediosDitos('Conduta: ibuprofeno 400 mg de 8 em 8 horas')).toEqual(['ibuprofeno 400 mg de 8 em 8 horas']);
    expect(entende('Remédios em uso:\nLosartana 50 mg, 1 comprimido à noite')).toEqual([]);
  });
});

describe('o que vira item da receita', () => {
  const sublinha = (t: string): string[] => entende(t).filter((x) => x.tipo === 'receita').map((x) => x.texto);
  it.each([
    'Não iniciar varfarina 5 mg 1 comprimido à noite',
    'Evitar prescrever dipirona 500 mg de 6 em 6 horas',
    'Suspendo varfarina 5 mg 1 comprimido à noite',
    'Nega uso de losartana 50 mg à noite',
    'Nega varfarina 5 mg 1 comprimido à noite',
    'Não renovo clonazepam 2 mg',
    'Oriento não iniciar varfarina 5 mg',
    'Evitar, por ora, iniciar varfarina 5 mg',
    'Prescrever dipirona 500 mg não é indicado',
    'Varfarina 5 mg 1 comprimido à noite, suspender',
    'Varfarina 5 mg 1 comprimido à noite, não usar mais',
    'Losartana 50 mg 1 comprimido à noite, tomava até ontem',
    'Dipirona 500 mg de 6 em 6 horas sem melhora',
    'Pediu para renovar clonazepam 2 mg',
    'Considerar iniciar varfarina 5 mg',
    'Iniciar varfarina 5 mg?',
    'Suspender:\nVarfarina 5 mg 1 comprimido à noite',
    'Conduta\nNão iniciar:\nVarfarina 5 mg 1 comprimido à noite',
  ])('frase negada, contada ou em dúvida não vira item: %s', (t) => {
    expect(remediosDitos(t)).toEqual([]);
    expect(sublinha(t)).toEqual([]);
  });
  it('condição antes do verbo vira item com a condição, letra por letra', () => expect(leRemedios('Se piorar, iniciar amoxicilina 500 mg de 8 em 8 horas').itens.map((x) => [x.nome, x.como])).toEqual([['amoxicilina 500 mg', 'Se piorar, iniciar amoxicilina 500 mg de 8 em 8 horas']]));
  it.each(['Iniciar fisioterapia 2 vezes por semana', 'Prescrevo fisioterapia 10 sessões', 'Iniciar exercícios em casa por 30 dias', 'Início súbito de dor há 3 dias', 'Renovo a receita', 'Iniciar dieta 1500 ml por dia'])('cuidado que não é remédio fica fora: %s', (t) => {
    expect(remediosDitos(t)).toEqual([]);
    expect(sublinha(t)).toEqual([]);
  });
  it.each([
    ['Iniciar losartana 50 mg 1 comprimido à noite', 'Losartana 50 mg'],
    ['Inicio amoxicilina de 8 em 8 horas por 7 dias', 'Amoxicilina'],
    ['Renovo losartana', 'Losartana'],
    ['Prescrevo dipirona 500 mg de 6 em 6 horas se dor, não passar de 4 por dia', 'Dipirona 500 mg'],
    ['Prescrevo doxiciclina 100 mg de 12 em 12 horas, evitar sol', 'Doxiciclina 100 mg'],
    ['Ibuprofeno 400 mg de 8 em 8 horas, não tomar em jejum', 'Ibuprofeno 400 mg'],
    ['Ibuprofeno 400 mg de 8 em 8 horas por 5 dias, início hoje', 'Ibuprofeno 400 mg'],
  ])('o que foi prescrito continua: %s', (t, nome) => {
    expect(remediosDitos(t)).toEqual([t]);
    expect(sublinha(t)).toEqual([nome]);
  });
  it('a negação de antes da vírgula não apaga o que se prescreve depois dela', () => {
    expect(remediosDitos('Nega alergias, prescrevo amoxicilina 500 mg de 8 em 8 horas')).toEqual(['prescrevo amoxicilina 500 mg de 8 em 8 horas']);
    expect(remediosDitos('Não renovo losartana 50 mg, prescrevo captopril 25 mg')).toEqual(['prescrevo captopril 25 mg']);
    expect(sublinha('Não renovo losartana 50 mg, prescrevo captopril 25 mg')).toEqual(['Captopril 25 mg']);
  });
});

describe('texto longo, ditado sem pular linha', () => {
  const FRASES = ['Refere dor lombar há três semanas', 'Nega febre', 'Em uso de losartana 50 mg à noite', 'Prescrevo dipirona 500 mg de 6 em 6 horas', 'Solicito radiografia da coluna', 'Retorno em 30 dias'];
  /** Quantas letras as regras limpam de acento para ler o texto. É a conta do trabalho, e não do relógio. */
  function lidas(t: string): number {
    let n = 0;
    const limpa = String.prototype.normalize;
    const v = vi.spyOn(String.prototype, 'normalize').mockImplementation(function (this: string, f?: string) {
      n += this.length;
      return limpa.call(this, f);
    });
    entende(t);
    v.mockRestore();
    return n;
  }
  it.each(['. ', '.\n', ':\n'])('o trabalho cresce com o texto, e não com o texto vezes as frases: separado por %j', (sep) => {
    const t = (n: number): string => FRASES.join(sep).concat(sep).repeat(n);
    expect(lidas(t(100))).toBeLessThan(lidas(t(10)) * 11);
    expect(lidas(t(100))).toBeLessThan(t(100).length * 5);
  });
  it('o que está bem acima, no mesmo bloco, continua valendo, e o bloco novo começa limpo', () => {
    const meio = 'Dor. Sono bom.\n'.repeat(200), remedio = 'Varfarina 5 mg 1 comprimido à noite';
    expect(remediosDitos(`Hoje. Suspender:\n${meio}${remedio}`)).toEqual([]);
    expect(remediosDitos(`Em uso contínuo\n${meio}${remedio}`)).toEqual([]);
    expect(remediosDitos(`Hoje. Suspender:\nEm uso contínuo\n${meio}\n${remedio}`)).toEqual([remedio]);
    expect(remediosDitos(`${meio}${remedio}`)).toEqual([remedio]);
    expect(remediosDitos(`Suspender:\n${meio}Iniciar:\n${remedio}`)).toEqual([remedio]);
  });
  const LOSARTANA = 'Losartana 50 mg 1 comprimido à noite';
  it.each<[string, string, boolean]>([
    ['a lista continua depois do primeiro remédio', `Suspender:\nDipirona 500 mg se dor.\n${LOSARTANA}`, false],
    ['a cabeça no fim de uma linha com outras frases', `Dor leve. Sono bom; suspender:\nDipirona 500 mg se dor.\n${LOSARTANA}`, false],
    ['a cabeça é a linha inteira, com a frase que veio antes', `Suspender hoje. Estes dois:\nDipirona 500 mg se dor.\n${LOSARTANA}`, false],
    ['a linha em branco acaba com a cabeça', `Suspender:\nDipirona 500 mg se dor.\n\n${LOSARTANA}`, true],
    ['a linha em branco acaba com o que está em uso', `Em uso de metformina. Sono bom.\n\n${LOSARTANA}`, true],
    ['linha só com espaço não é linha em branco', `Suspender:\n \n${LOSARTANA}`, false],
    ['em uso, partido em duas linhas, não é em uso', `Fica em\nuso livre.\n${LOSARTANA}`, true],
    ['quebra de linha do Windows', `Sono bom.\r\nSuspender:\r\n\r\n${LOSARTANA}`, false],
    ['quebra de linha colada de outro programa', `Suspender:\rDipirona 500 mg se dor. ${LOSARTANA}`, false],
    ['acento solto acima', `${'Medicações da família.'.normalize('NFD')}\n${LOSARTANA}`, false],
    ['frase de acento solto entre duas linhas em branco', `Dor.\n\n${'Remédios em uso: insulina'.normalize('NFD')}\n\n${LOSARTANA}`, true],
    ['título das notas antigas: só na conduta', `Conduta\n${LOSARTANA}\n\nOrientações\nIbuprofeno 400 mg de 8 em 8 horas`, true],
    ['em uso não vale quando há título', `Queixa\nEm uso de metformina.\nConduta\n${LOSARTANA}`, true],
  ])('a mesma linha entra ou não na receita pelo que está acima: %s', (_, t, entra) => {
    const de = t.indexOf(LOSARTANA);
    expect(remediosDitos(t)).toEqual(entra ? [LOSARTANA] : []);
    expect(entende(t).filter((x) => x.tipo === 'receita').map((x) => [x.texto, x.de, x.ate])).toEqual(entra ? [['Losartana 50 mg', de, de + 15]] : []);
  });
  it('letra por letra e trocando de paciente, uma leitura não deixa nada para a outra', () => {
    const a = `Em uso de metformina. Suspender:\nDipirona 500 mg se dor.\n\n${LOSARTANA}.\n${LOSARTANA}`, b = `Sono bom.\n${LOSARTANA}`;
    const so = entende(b);
    for (let i = 0; i <= a.length; i++) {
      entende(a.slice(0, i));
      expect(entende(b)).toEqual(so);
    }
    expect(so.map((x) => x.texto)).toEqual(['Losartana 50 mg']);
    expect(remediosDitos(a)).toEqual([LOSARTANA, LOSARTANA]);
  });
});

describe('lacunas', () => {
  it('anda, dá a volta e volta para trás', () => {
    const t = 'a ___ b ____ c';
    expect(lacunas(t)).toEqual([[2, 5], [8, 12]]);
    expect(proximaLacuna(t, 0)).toEqual([2, 5]);
    expect(proximaLacuna(t, 5)).toEqual([8, 12]);
    expect(proximaLacuna(t, 12)).toEqual([2, 5]);
    expect(proximaLacuna(t, 12, true)).toEqual([2, 5]);
    expect(proximaLacuna('nada', 0)).toBeNull();
  });
});

describe('leitura por regras', () => {
  const tipos = (t: string): string[] => entende(t).map((x) => `${x.tipo}:${x.texto}`);
  it('liga a frase à ação e aponta o lugar certo', () => {
    const a = entende(T, ['lombar']);
    expect(a.map((x) => x.tipo)).toEqual(['exame', 'retorno']);
    expect(a[0]?.texto).toBe('Radiografia lombar');
    expect(T.slice(a[1]!.de, a[1]!.ate)).toBe('Retorno em 30 dias');
    expect(a[1]?.dias).toBe(30);
  });
  it('não lê negação nem passado', () => {
    expect(tipos('Nega dor no joelho')).toEqual([]);
    expect(tipos('Trouxe exame, fez retorno em 10 dias')).toEqual([]);
    expect(tipos('Não prescrevo dipirona')).toEqual([]);
    expect(tipos('Sem alergia a dipirona')).toEqual([]);
  });
  it('conta semanas, meses e números por extenso', () => {
    expect(entende('Reavaliar em duas semanas')[0]?.dias).toBe(14);
    expect(entende('Volta em 2 meses')[0]?.dias).toBe(60);
  });
  it('acha remédio, alergia nova e dor com lado', () => {
    expect(tipos('Prescrevo amoxicilina 500 mg de 8 em 8 horas')).toEqual(['receita:Amoxicilina 500 mg']);
    expect(tipos('Conta alergia a dipirona desde criança')).toEqual(['alergia:Dipirona']);
    expect(entende('alergia a penicilina', [], ['Penicilina'])).toEqual([]);
    expect(entende('Dor no joelho esquerdo')[0]).toMatchObject({ tipo: 'corpo', regiao: 'joelho', lado: 'esquerdo' });
    expect(entende('Dor no joelho', ['joelho'])).toEqual([]);
  });
  it('não inventa o lado da dor', () => {
    expect(entende('Dor no joelho')[0]).toMatchObject({ regiao: 'joelho', lado: null, semLado: true, texto: 'Joelho, escolha o lado' });
    expect(entende('Dor no joelho direito e esquerdo')[0]).toMatchObject({ lado: null, semLado: true });
    expect(entende('Dor no joelho direito')[0]).toMatchObject({ lado: 'direito', semLado: false });
    expect(entende('Dor na nuca')[0]).toMatchObject({ lado: null, semLado: false, texto: 'Nuca' });
  });
  it('na conduta, remédio com dose e jeito de tomar é receita mesmo sem verbo', () => {
    expect(tipos('Conduta\nIbuprofeno 400 mg de 8 em 8 horas por 5 dias. Retorno em 15 dias.')).toEqual(['receita:Ibuprofeno 400 mg', 'retorno:Em 15 dias']);
    expect(tipos('Conduta\nLosartana potássica 50 mg, 1 comprimido à noite')).toEqual(['receita:Losartana potássica 50 mg']);
    // O que a pessoa conta, o que se mede e o que se suspende não são receita.
    expect(tipos('Queixa\nIbuprofeno 400 mg de 8 em 8 horas')).toEqual([]);
    expect(tipos('Conduta\nGlicose 98 mg. Suspender losartana 50 mg à noite. Sem dipirona 500 mg se dor')).toEqual([]);
    expect(faltas('Queixa\na\n\nExame\nb\n\nConduta\nRetorno em 15 dias\n\nOrientações\nc', entende('Retorno em 15 dias').map((x) => ({ ...x, feito: false })), 0)[0]?.texto).toBe('Retorno em 15 dias');
  });
  it('lê o jeito curto de anotar, e não só o "solicito"', () => {
    expect(tipos('Pedir hemograma e TSH')).toEqual(['exame:Hemograma, TSH']);
    expect(tipos('Solicitar ultrassom de abdome')).toEqual(['exame:Ultrassom de abdome']);
    expect(tipos('Retorno 30 dias')).toEqual(['retorno:Em 30 dias']);
    expect(tipos('RTO: 15 dias')).toEqual(['retorno:Em 15 dias']);
    expect(tipos('Retornar em 2 semanas')).toEqual(['retorno:Em 14 dias']);
    expect(tipos('Iniciar losartana 50 mg')).toEqual(['receita:Losartana 50 mg']);
    expect(remediosDitos('Dor.\nPrescrever dipirona 500 mg')).toEqual(['Prescrever dipirona 500 mg']);
    // Recado não é pedido, e o que já passou não é retorno marcado.
    expect(tipos('Pedir ao marido que venha junto. Pedir para ligar amanhã. Pedir à filha que traga os exames')).toEqual([]);
    expect(tipos('Não pedir hemograma. Retorno de 30 dias da cirurgia')).toEqual([]);
  });
  it('remédio, exame e retorno na mesma frase: cada um com o que é seu', () => {
    const t = 'Prescrevo dipirona 500 mg de 6 em 6 horas por 3 dias, solicito ressonância do ombro direito e hemograma, e retorno em 90 dias.';
    expect(tipos(t)).toEqual(['receita:Dipirona 500 mg', 'exame:Ressonância do ombro direito, Hemograma', 'retorno:Em 90 dias']);
    // A folha que a pessoa leva não diz "solicito" nem "retorno" no jeito de tomar.
    expect(remediosDitos(t)).toEqual(['Prescrevo dipirona 500 mg de 6 em 6 horas por 3 dias']);
    expect(tipos('Solicito raio x do joelho, atestado de 3 dias e retorno em 10 dias')).toEqual(['exame:Raio x do joelho', 'atestado:De 3 dias', 'retorno:Em 10 dias']);
  });
  it('exame em dúvida ainda não é pedido', () => {
    expect(tipos('Se piorar, solicitar tomografia. Talvez pedir ressonância na próxima')).toEqual([]);
  });
  it('pedido sem "solicito" também liga, quando a frase é só o pedido', () => {
    for (const [t, e] of [
      ['Hemograma e TSH', 'Hemograma, TSH'], ['hemograma, tsh e t4 livre', 'Hemograma, Tsh, T4 livre'], ['Peço USG de abdome', 'USG de abdome'], ['Colher lipidograma', 'Lipidograma'],
      ['Colher glicemia em jejum e creatinina em 3 meses', 'Glicemia em jejum, Creatinina'], ['Repetir hemograma em 30 dias', 'Hemograma'], ['- ECG', 'ECG'], ['CD: raio x de tórax PA e perfil', 'Raio x de tórax PA e perfil'],
      ['Cansaço há um mês, hemograma e ferritina', 'Hemograma, Ferritina'], ['Em uso de losartana. Hemograma e TSH.', 'Hemograma, TSH'], ['Conduta:\nHemograma completo', 'Hemograma completo'], ['Ressonância do joelho direito', 'Ressonância do joelho direito'],
    ] as const) expect(tipos(t).filter((x) => x.startsWith('exame')), t).toEqual([`exame:${e}`]);
    expect(tipos('Retorno em 30 dias com hemograma e TSH')).toEqual(['retorno:Em 30 dias', 'exame:Hemograma, TSH']);
    // O pedido não entra no jeito de tomar que vai para o papel.
    expect(tipos('Prescrevo losartana 50 mg 1 comprimido por dia, hemograma e TSH')).toEqual(['receita:Losartana 50 mg', 'exame:Hemograma, TSH']);
    expect(remediosDitos('Prescrevo losartana 50 mg 1 comprimido por dia, hemograma e TSH')).toEqual(['Prescrevo losartana 50 mg 1 comprimido por dia']);
  });
  it('exame já feito, resultado e dúvida não viram pedido', () => {
    for (const t of [
      'Hemograma normal', 'Trouxe USG', 'Traz hemograma e TSH', 'Trouxe exames. Hemograma e TSH.', 'Traz laudo, hemograma e TSH', 'Hemograma e TSH normais', 'TSH 2,3, glicemia 98', 'Glicemia em jejum 98', 'Hemograma ok, TSH', 'Resultados:\nHemograma\nTSH',
      'Exames: hemograma, TSH', 'Hemograma de ontem', 'USG de abdome sem alterações', 'Sem hemograma', 'ECG ritmo sinusal', 'Colesterol alto', 'Hemograma colhido', 'Já fez hemograma', 'Se febre, hemograma', 'Talvez hemograma', 'Hemograma?', 'Não colher hemograma', 'Queixa\nHemograma e TSH\n\nConduta\nRepouso',
      'Mãe fez colonoscopia', 'Glicemia controlada', 'Pedido de exame feito pela UPA, hemograma',
    ]) expect(tipos(t).filter((x) => x.startsWith('exame')), t).toEqual([]);
  });
  it('separa vários exames', () => {
    expect(tipos('Solicito hemograma, glicose e exame de vitamina D para o retorno')).toEqual(['exame:Hemograma, Glicose, Vitamina D']);
  });
});

describe('espelho', () => {
  it('junta de volta no texto original', () => {
    const p = pedacos(T, entende(T));
    expect(p.map((x) => x.t).join('')).toBe(`${T}\u200b`);
    expect(p.find((x) => x.tom === 'lacuna')?.t).toBe('___');
    expect(p.filter((x) => x.tom === 'titulo').map((x) => x.t)).toEqual(['Queixa', 'Exame', 'Conduta', 'Orientações']);
  });
});

describe('barra', () => {
  it('abre no começo da palavra e não em data', () => {
    expect(barraEm('oi /ret', 7)).toEqual({ de: 3, ate: 7, busca: 'ret' });
    expect(barraEm('21/12', 5)).toBeNull();
    expect(barraEm('/', 1)?.busca).toBe('');
  });
});

describe('faltas', () => {
  it('só a folha vazia impede', () => {
    expect(faltas('', [])).toMatchObject([{ tipo: 'texto', impede: true }]);
    expect(faltas('Dor lombar. Repouso.', [])).toEqual([]);
    expect(faltas(T, []).map((x) => [x.texto, x.impede])).toEqual([['1 lacuna no texto', false]]);
    expect(faltas(T, [], 1).map((x) => x.tipo)).toContain('receita');
    // Contar da IA lembra, e nunca segura.
    expect(faltas('Dor lombar.', [], 0, 'Receita', [], true)).toMatchObject([{ tipo: 'ia', impede: false }]);
  });
  it('ficha preenchida e não guardada segura o encerramento', () => {
    const l = faltas('Dor lombar. Repouso.', [], 0, 'Receita', [{ id: 'pe', nome: 'Ficha do pé', falta: '' }, { id: 'mapa', nome: 'Mapa de aplicação', falta: 'Falta tocar no desenho onde aplicou.' }]);
    expect(l.map((x) => [x.id, x.texto, x.acao, x.impede])).toEqual([['pe', 'Ficha do pé sem guardar', 'Guardar', true], ['mapa', 'Mapa de aplicação sem guardar', 'Abrir', true]]);
    expect(l[1]!.porque).toBe('Falta tocar no desenho onde aplicou.');
  });
  it('o modelo que entra começa na primeira lacuna dele', () => {
    const t = 'Dor há ___ dias.\n\nQueixa: ___ há ___';
    expect(proximaLacuna(t, t.indexOf('Queixa'))![0]).toBe(t.indexOf('___ há'));
  });
});

describe('dois textos', () => {
  it('mostra o que é de cada um e junta sem perder nada', () => {
    const d = diferenca('a\nmeu\nc', 'a\noutro\nc');
    expect(d.map((x) => x.de)).toEqual(['igual', 'meu', 'outro', 'igual']);
    expect(junta('a\nmeu\nc', 'a\noutro\nc')).toBe('a\nmeu\noutro\nc');
  });
});
it('o bloco que já está no texto não entra de novo', () => {
  expect(jaEsta('Bem.\n\nCasa: banheiro\n  sem barra.\n', 'Casa: banheiro sem barra.')).toBe(true);
  expect(jaEsta('Bem.', 'Casa: banheiro sem barra.')).toBe(false);
});
