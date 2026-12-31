import { describe, expect, it } from 'vitest';
import { diferenca, junta } from './conflito';
import { barraEm, blocos, conteudo, entende, faltas, jaEsta, juntaParte, lacunas, pedacos, poeParte, proximaLacuna, remediosDitos, vazia } from './evolucao';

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
