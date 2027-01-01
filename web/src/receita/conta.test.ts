import { beforeAll, describe, expect, it } from 'vitest';
import { leRemedios } from '../atendimento/le';
import { semAcento } from '../nucleo/texto';
import type { ItemReceita } from '../nucleo/tipos';
import { ficaAssim } from './conta';
import { ateQuando, faltaDe, itemDe, leInstrucao } from './leitura';
import { prontos } from './separa';
import { unidadeDita } from './unidade';

beforeAll(() => prontos());
const itens = (t: string): ItemReceita[] => leRemedios(t).itens.map((x) => itemDe({ id: null, nome: x.nome, unidade: unidadeDita(x.como, x.nome) }, x.como));
const diz = (t: string): string[] => itens(t).map((i) => `${i.nome}: ${i.dose ?? '?'} ${i.unidade || '?'}, ${i.vezes ?? '?'}x, ${i.continuo ? 'sempre' : (i.dias ?? '?')}, ${i.quantidade ?? '?'}`);
const naoLi = (t: string): string[] => leRemedios(t).naoLi.map((x) => x.trecho);

describe('número que não é intervalo', () => {
  it.each([
    ['data de começar', 'Prescrevo azitromicina 500 mg 1 comprimido ao dia por 5 dias, iniciar 06/01', 'azitromicina 500 mg: 1 comprimido, 1x, 5, 5'],
    ['data de começar com o mesmo número', 'Prescrevo cefalexina 500 mg 1 cápsula de 6/6h por 7 dias a partir de 08/08', 'cefalexina 500 mg: 1 cápsula, 4x, 7, 28'],
    ['pressão', 'Prescrevo anlodipino 5 mg 1 comprimido à noite por 30 dias se PA maior que 18/11', 'anlodipino 5 mg: 1 comprimido, 1x, 30, 30'],
    ['meio comprimido', 'Prescrevo clonazepam 2 mg 1/2 cp à noite por 30 dias', 'clonazepam 2 mg: 0.5 comprimido, 1x, 30, 15'],
    ['meio comprimido, com o sinal', 'Prescrevo clonazepam 2 mg ½ comprimido à noite por 30 dias', 'clonazepam 2 mg: 0.5 comprimido, 1x, 30, 15'],
    ['um quarto', 'Prescrevo sinvastatina 40 mg 1/4 comprimido à noite por 30 dias', 'sinvastatina 40 mg: 0.25 comprimido, 1x, 30, 8'],
    ['dois tamanhos', 'Prescrevo Amoxi+clav 875/125 1cp 12/12h por 7 dias', 'Amoxi+clav 875/125: 1 comprimido, 2x, 7, 14'],
  ])('%s', (_, frase, certo) => expect(diz(frase)).toEqual([certo]));
  it.each(['de 1 em 2 horas', 'de 03 em 01 horas', '1/2h', '13/8', '03/01', '5/5h', 'de 5 em 5 horas'])('"%s" não vira quantas vezes', (t) => expect(leInstrucao(`1 comprimido ${t} por 5 dias`).vezes).toBe(0));
  it.each([['6/6h', 4], ['8/8', 3], ['12/12 hs', 2], ['4/4h', 6], ['de 8 em 8 horas', 3], ['às 8h e às 14h', 2], ['às 7h, 13h e 21h', 3], ['2x/d', 2], ['3x/dia', 3]])('"%s" é', (t, n) => expect(leInstrucao(`1 comprimido ${t} por 5 dias`).vezes).toBe(n));
  it('dose por peso não entra no nome e espera conferência', () => {
    const [i] = itens('Prescrevo amoxicilina 50 mg/kg/dia, 5 ml de 8 em 8 horas por 10 dias');
    expect(i).toMatchObject({ nome: 'amoxicilina', dose: 5, vezes: 3 });
    expect(faltaDe(i!)).toBe('conferir “50 mg/kg/dia”');
  });
});

describe('o que não foi entendido aparece', () => {
  it.each([
    ['1 comprimido de 8 em 8 horas por 7 dias, dobrar no terceiro', 'conferir “dobrar no”'],
    ['1 comprimido à noite por 30 dias, PA 13/8', 'conferir “PA 13/8”'],
    ['1 comprimido ao dia por 7 dias e pomada 2 vezes ao dia', 'conferir “e pomada”'],
    ['2 cápsulas em jejum por 4 a 8 semanas', 'até quando, em dias'],
  ])('%s', (frase, falta) => expect(faltaDe(itemDe({ id: null, nome: 'Remédio', unidade: 'comprimido' }, frase))).toContain(falta.slice(0, 16)));
  it('a pessoa leu e confirmou: fica pronto, e uma letra diferente pergunta de novo', () => {
    const f = '1 comprimido à noite por 30 dias, alvo 12/8';
    const i = (t: string): string => faltaDe(itemDe({ id: null, nome: 'Remédio', unidade: 'comprimido' }, t));
    expect(i(f)).toContain('conferir');
    ficaAssim(f);
    expect(i(f)).toBe('');
    expect(i(`${f} ou 13/8`)).toContain('conferir');
  });
  it('dose que muda guarda a frase e pede só a quantidade', () => {
    for (const f of ['3 comprimidos de manhã por 5 dias, depois 2 comprimidos por 5 dias, depois 1 comprimido por 5 dias', '1 a 2 comprimidos de 6 em 6 horas por 3 dias']) {
      const i = itemDe({ id: null, nome: 'Remédio', unidade: 'comprimido' }, f);
      expect([i.instrucao, i.quantidade, faltaDe(i)]).toEqual([f, null, 'a quantidade']);
    }
  });
});

describe('remédio que se viu e não virou item', () => {
  it.each([
    ['Nebacetin aplicar 2x ao dia por 7 dias', 'Nebacetin'],
    ['Lacrifilm 1 gota em cada olho 4x ao dia por 30 dias', 'Lacrifilm'],
    ['Prescrevo prednisona 20 mg 1 comprimido de manhã por 5 dias; nebacetin 3x ao dia', 'nebacetin'],
    ['Faço dipirona 1 g 1 comprimido agora', 'dipirona'],
    ['trocar losartana 50 por olmesartana 20 mg 1 cp ao dia', 'olmesartana'],
    ['Receita:\nAlopurinol 300 1x dia (não iniciar na crise)', 'Alopurinol'],
    ['Vou passar Lacrifilm.', 'Lacrifilm'], ['Deixo receita de Lacrifilm.', 'Lacrifilm'], ['Vou passar Lacrifilm e Hipoglós', 'Hipoglós'], ['Receita:\nLacrifilm', 'Lacrifilm'],
    ['Prescrevo cefalexina 500 mg 1 cápsula 6/6h por 7 dias; Nebacetin 2x/dia. Vou passar Lacrifilm.', 'Lacrifilm'],
  ])('%s', (t, nome) => expect(naoLi(t).join()).toContain(nome));
  it.each(['Prescrevo Lacrifilm.', 'Receito lacrifilm.'])('"%s" vira item sem dose, que a tela manda completar', (t) => {
    const l = itens(t);
    expect(l).toHaveLength(1);
    expect(faltaDe(l[0]!)).not.toBe('');
  });
  it.each(['Em uso de losartana 50 mg 1x ao dia.', 'Alérgica a dipirona.', 'Nega uso de AAS.', 'Suspendo enalapril.', 'Dor à noite, 3x por semana. Retorno em 30 dias.', 'Prescrevo fisioterapia 2x por semana por 30 dias', 'Oriento caminhada 3 vezes por semana.', 'Prescrevo repouso e hidratação.', 'Vou passar o caso para a colega.', 'Vou passar Davi para a Dra. Marina.', 'Dou atestado de 2 dias.', 'Não prescrevo Lacrifilm.', 'Dou alta. Oriento repouso.', 'Receita:\nRepouso', 'PA 13/8, FC 80, peso 70 kg.'])('"%s" não é pendência', (t) => expect(naoLi(t)).toEqual([]));
  it.each([
    'Deixo receita de amoxicilina 500 mg 1 cp 8/8h por 7 dias', 'Receitado amoxicilina 500 mg 1 cp 8/8h por 7 dias', 'Dou amoxicilina 500 mg 1 cp 8/8h por 7 dias', 'Vou passar amoxicilina 500 mg 1 cp 8/8h por 7 dias', 'Libero amoxicilina 500 mg 1 cp 8/8h por 7 dias',
  ])('"%s" vira item', (t) => expect(diz(t)).toEqual(['amoxicilina 500 mg: 1 comprimido, 3x, 7, 21']));
  it('"aumento" vale o tamanho novo', () => expect(diz('Aumento sertralina de 50 para 100 mg, 1 cp de manhã por 30 dias')).toEqual(['sertralina 100 mg: 1 comprimido, 1x, 30, 30']));
  it('receita que veio de outro lugar não é de hoje', () => expect(itens('Receitado amoxicilina 500 mg 1 cp 8/8h por 7 dias pela UPA')).toEqual([]));
});

it('com começo marcado, o último dia não se conta de hoje', () => {
  expect(ateQuando('1 comprimido de manhã por 5 dias a partir de 03/01', '2027-01-01', 5)).toBe('5 dias');
  expect(ateQuando('1 comprimido de manhã por 5 dias', '2027-01-01', 5)).toBe('terça, 05/01');
  expect(ateQuando('1 comprimido depois de comer por 5 dias', '2027-01-01', 5)).toBe('terça, 05/01');
});
describe('a unidade é a da frase', () => {
  it('meio comprimido de um remédio em cápsula espera a pessoa; inteiro conta igual', () => {
    const amoxi = { id: 'a', nome: 'Amoxicilina 500 mg', unidade: 'cápsula' };
    const meio = itemDe(amoxi, '1/2 cp 8/8h por 7 dias');
    expect(meio).toMatchObject({ dose: null, quantidade: null });
    expect(faltaDe(meio)).toBe('quanto tomar em cápsulas');
    // O rascunho guardado antes desta regra também para.
    expect(faltaDe({ ...meio, dose: 0.5, quantidade: 11 })).toBe('quanto tomar em cápsulas');
    expect(faltaDe(itemDe(amoxi, '1 cp 8/8h por 7 dias'))).toBe('');
    expect(faltaDe(itemDe(amoxi, 'meia cápsula de 8 em 8 horas por 7 dias'))).toBe('');
  });
  it.each([
    ['Prescrevo Aerolin 2 jatos de 6 em 6 horas por 5 dias', 'Aerolin: 2 jato, 4x, 5, 40'],
    ['Prescrevo enoxaparina 40 mg 1 ampola por dia por 10 dias', 'enoxaparina 40 mg: 1 ampola, 1x, 10, 10'],
    ['Prescrevo Lantus 24 UI à noite por 30 dias', 'Lantus: 24 unidade, 1x, 30, 720'],
    ['Prescrevo mupirocina pomada de 12 em 12 horas por 7 dias', 'mupirocina pomada: ? aplicação, 2x, 7, ?'],
    ['Prescrevo Fulanol 30 mg de 12 em 12 horas por 7 dias', 'Fulanol 30 mg: ? ?, 2x, 7, ?'],
  ])('%s', (t, certo) => expect(diz(t)).toEqual([certo]));
  it('NPH e regular são dois remédios, e a dose da manhã não some', () => {
    expect(itens('Prescrevo insulina NPH 20 UI de manhã e 10 UI à noite uso contínuo e insulina regular 6 UI antes do almoço uso contínuo').map((i) => [i.nome, i.dose, i.unidade, i.vezes, i.quantidade])).toEqual([['insulina NPH', 20, 'unidade', 2, 900], ['insulina regular', 6, 'unidade', 1, 180]]);
    expect(itens('Receita:\nNPH 18ui manha e 8ui noite sc uso continuo')[0]).toMatchObject({ dose: 18, vezes: 2, quantidade: 780 });
  });
});

/* ---------- propriedade: vale para frase que ninguém escreveu antes ---------- */
/** Sorteio com semente fixa: a mesma frase que falhou ontem falha hoje. */
function sorteio(s: number): () => number {
  return () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 2 ** 32);
}
const NOMES = ['losartana', 'amoxicilina', 'dipirona', 'prednisona', 'sertralina', 'Rivotril', 'omeprazol', 'ibuprofeno', 'metformina', 'clonazepam', 'loratadina', 'furosemida', 'azitromicina', 'tramadol'];
const TAMANHOS = [' 50 mg', ' 500mg', ' 20 mg', ' 1 g', ' 2,5 mg', ''];
const QUANTOS: [string, number][] = [['1 comprimido', 1], ['1cp', 1], ['2 cp', 2], ['1/2 cp', 0.5], ['½ comprimido', 0.5], ['1/4 de comprimido', 0.25], ['1 e 1/2 comprimido', 1.5], ['meio comprimido', 0.5], ['1 cápsula', 1], ['20 gotas', 20], ['5 ml', 5], ['', 0]];
const RITMOS: [string, number][] = [['8/8h', 3], ['12/12h', 2], ['6/6', 4], ['de 4 em 4 horas', 6], ['1x ao dia', 1], ['2x/d', 2], ['3x/dia', 3], ['à noite', 1], ['de manhã e à noite', 2], ['às 8h e às 20h', 2], ['às 7h, 13h e 21h', 3], ['', 0], ['de 4/6h', 0], ['a cada 4 a 6 horas', 0]];
const PRAZOS: [string, number][] = [['por 7 dias', 7], ['5 dias', 5], ['10d', 10], ['por 2 semanas', 14], ['uso contínuo', 0], ['', 0]];
const RUIDO = ['', '', '', ', iniciar 03/01', ', a partir de 08/08', ' até 12/01', ', começar em 06/06', ', PA 13/8', ' se PA > 16/10', ', meta 12/12', ' (PA 130/80 hoje)', ', 50 mg/kg/dia', ', 10 mg/kg/dose', ', exame dia 04/04'];
const VERBOS = ['Prescrevo ', 'Receito ', 'Inicio ', 'Deixo receita de ', 'Vou passar ', 'Dou ', 'Receitado ', 'Associo ', 'CD: ', 'Receita: ', 'Conduta:\n', 'Receita:\n', ''];
const ENTRE = [' e ', ', ', '; ', ' + ', '\n', '. ', ' mais '];

describe('propriedade', () => {
  it('em milhares de frases, nenhum intervalo, dose ou nome é inventado nem some', () => {
    const r = sorteio(20270101), um = <T,>(l: T[]): T => l[Math.floor(r() * l.length)]!, erros: string[] = [];
    let lidos = 0;
    for (let n = 0; n < 6000; n++) {
      const verbo = um(VERBOS), quantos = 1 + Math.floor(r() * 3), liga = um(ENTRE), nomes = new Set<string>();
      while (nomes.size < quantos) nomes.add(um(NOMES));
      const ditos = [...nomes].map((nome) => {
        const [q, dose] = um(QUANTOS), [f, vezes] = um(RITMOS), [p, dias] = um(PRAZOS);
        return { nome, dose, vezes, dias, t: `${nome}${um(TAMANHOS)} ${[q, f, p].filter(Boolean).join(' ')}${um(RUIDO)}`.trim() };
      });
      const frase = verbo + ditos.map((x) => x.t).join(liga), l = leRemedios(frase), lista = itens(frase);
      const visto = semAcento([...l.duvida, ...l.naoLi.map((x) => x.trecho)].join(' | '));
      for (const d of ditos) {
        const seu = lista.filter((i) => semAcento(i.nome).startsWith(semAcento(d.nome)));
        // Nome solto, sem dose, hora nem verbo que mande tomar, é conversa: só se cobra o que a frase manda tomar.
        const manda = /^(?:Presc|Receit|Deixo|Vou|Dou)/.test(verbo) ? true : /\d/.test(d.t) && (d.vezes > 0 || d.dose > 0);
        if (!seu.length && !visto.includes(semAcento(d.nome)) && manda) erros.push(`sumiu ${d.nome}: ${frase}`);
        for (const i of seu) {
          lidos++;
          const falta = faltaDe(i);
          if (i.vezes && i.vezes !== d.vezes && !(d.vezes === 0 && i.vezes === 1 && falta)) erros.push(`${i.vezes} vezes em ${d.nome}: ${frase}`);
          if (i.dose && i.dose !== d.dose) erros.push(`dose ${i.dose} em ${d.nome}: ${frase}`);
          if (i.dias && i.dias !== d.dias) erros.push(`${i.dias} dias em ${d.nome}: ${frase}`);
          if (!falta && i.quantidade !== Math.ceil(d.dose * d.vezes * (d.dias || 30))) erros.push(`total ${i.quantidade} em ${d.nome}: ${frase}`);
          if (!falta && /kg|13\/8|130\/80|12\/12$/.test(d.t) && !/12\/12h/.test(d.t)) erros.push(`pronto com sobra em ${d.nome}: ${frase}`);
        }
      }
    }
    expect(erros.slice(0, 12)).toEqual([]);
    expect(lidos).toBeGreaterThan(5000);
  }, 120_000);
});
