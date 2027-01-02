import { beforeAll, describe, expect, it } from 'vitest';
import { leRemedios } from '../atendimento/le';
import { semAcento } from '../nucleo/texto';
import { FRASES } from './frases.exemplos';
import { prontos } from './separa';

beforeAll(() => prontos());
const itens = (t: string): { nome: string; como: string }[] => leRemedios(t).itens;
const diz = (t: string): string[] => itens(t).map((i) => `${i.nome} {${i.como}}`);
const naoLi = (t: string): string[] => leRemedios(t).naoLi.map((x) => x.trecho);
/** O que a pessoa vê: no papel, na pergunta ou na lista do que ficou fora da receita. */
const aparece = (t: string): string => { const l = leRemedios(t); return [...l.itens.map((i) => `${i.nome} ${i.como}`), ...l.naoLi.map((x) => x.trecho), ...l.fora.map((x) => x.trecho)].join(' | '); };
const numeros = (t: string): string[] => t.replace(/½/g, '1/2').match(/\d+(?:[.,]\d+)?/g) ?? [];

/** O número que a pessoa escreveu para o remédio e a tela deixaria de fora sem avisar. Pressão medida e número de lista não são dele. */
function perdeu(frase: string): string[] {
  const visto = aparece(frase), tem = numeros(visto);
  return numeros(frase.replace(/^PA [\d/]+|^\d\)/gm, '')).filter((n) => { const k = tem.indexOf(n); if (k >= 0) tem.splice(k, 1); return k < 0; });
}

describe('oitenta frases do consultório', () => {
  it.each(FRASES)('%s', (frase, certo) => {
    const l = leRemedios(frase), visto = semAcento([...l.itens.map((i) => `${i.nome} ${i.como}`), ...l.naoLi.map((x) => x.trecho)].join(' | '));
    for (const q of certo) {
      expect(visto).toContain(semAcento(q.n));
      if (q.tem) expect(visto).toContain(semAcento(q.tem));
    }
    expect(l.itens.length).toBeLessThanOrEqual(certo.length);
    if (certo.length) expect(perdeu(frase)).toEqual([]);
  });
});

describe('remédio que se viu e não virou item', () => {
  it.each([
    ['Nebacetin aplicar 2x ao dia por 7 dias', 'Nebacetin'],
    ['Prescrevo prednisona 20 mg 1 comprimido de manhã por 5 dias; nebacetin 3x ao dia', 'nebacetin'],
    ['Faço dipirona 1 g 1 comprimido agora', 'dipirona'],
    ['Receita:\nAlopurinol 300 1x dia (não iniciar na crise)', 'Alopurinol'],
    ['Vou passar Lacrifilm.', 'Lacrifilm'], ['Deixo receita de Lacrifilm.', 'Lacrifilm'], ['Vou passar Lacrifilm e Hipoglós', 'Hipoglós'], ['Receita:\nLacrifilm', 'Lacrifilm'],
    ['Prescrevo cefalexina 500 mg 1 cápsula 6/6h por 7 dias; Nebacetin 2x/dia. Vou passar Lacrifilm.', 'Lacrifilm'],
  ])('%s', (t, nome) => expect(aparece(t)).toContain(nome));
  it.each(['Prescrevo Lacrifilm.', 'Receito lacrifilm.'])('"%s" vira item sem dose, que a tela manda completar', (t) => {
    const l = itens(t);
    expect(l).toHaveLength(1);
    expect(l[0]!.como).toBe('');
  });
  it.each(['Em uso de losartana 50 mg 1x ao dia.', 'Alérgica a dipirona.', 'Nega uso de AAS.', 'Suspendo enalapril.', 'Dor à noite, 3x por semana. Retorno em 30 dias.', 'Prescrevo fisioterapia 2x por semana por 30 dias', 'Oriento caminhada 3 vezes por semana.', 'Prescrevo repouso e hidratação.', 'Vou passar o caso para a colega.', 'Vou passar Davi para a Dra. Marina.', 'Dou atestado de 2 dias.', 'Não prescrevo Lacrifilm.', 'Dou alta. Oriento repouso.', 'Receita:\nRepouso', 'PA 13/8, FC 80, peso 70 kg.'])('"%s" não é pendência', (t) => expect(naoLi(t)).toEqual([]));
  it.each([
    'Deixo receita de amoxicilina 500 mg 1 cp 8/8h por 7 dias', 'Receitado amoxicilina 500 mg 1 cp 8/8h por 7 dias', 'Dou amoxicilina 500 mg 1 cp 8/8h por 7 dias', 'Vou passar amoxicilina 500 mg 1 cp 8/8h por 7 dias', 'Libero amoxicilina 500 mg 1 cp 8/8h por 7 dias',
  ])('"%s" vira item', (t) => expect(diz(t)).toEqual(['amoxicilina 500 mg {1 cp 8/8h por 7 dias}']));
  it.each([['Lacrifilm 1 gota em cada olho 4x ao dia por 30 dias', 'Lacrifilm {1 gota em cada olho 4x ao dia por 30 dias}'], ['trocar losartana 50 por olmesartana 20 mg 1 cp ao dia', 'olmesartana 20 mg {1 cp ao dia}']])('"%s" vira item inteiro', (t, certo) => expect(diz(t)).toEqual([certo]));
  it('"aumento" vale o tamanho novo', () => expect(diz('Aumento sertralina de 50 para 100 mg, 1 cp de manhã por 30 dias')).toEqual(['sertralina 100 mg {1 cp de manhã por 30 dias}']));
  it('"reduzo para meio comprimido" diz quanto tomar, sem o "para"', () => expect(diz('Reduzo clonazepam 2 mg para meio comprimido à noite por 30 dias')).toEqual(['clonazepam 2 mg {meio comprimido à noite por 30 dias}']));
  it('o verbo de quem continua não entra no nome, e o que segue igual não pergunta', () => {
    expect(leRemedios('Fica com omeprazol 20 mg por mais 4 semanas: 1 cápsula em jejum por 28 dias.').itens.map((x) => [x.nome, x.como])).toEqual([['omeprazol 20 mg', 'por mais 4 semanas: 1 cápsula em jejum por 28 dias']]);
    for (const t of ['Segue com levotiroxina 75 mcg em jejum.', 'MUC: enalapril 20 mg 12/12h, metformina 850 mg 3x ao dia, AAS 100 mg.']) expect([leRemedios(t).itens, leRemedios(t).naoLi], t).toEqual([[], []]);
  });
  it('receita que veio de outro lugar não é de hoje', () => expect(itens('Receitado amoxicilina 500 mg 1 cp 8/8h por 7 dias pela UPA')).toEqual([]));
});

/* ---------- propriedade: vale para frase que ninguém escreveu antes ---------- */
/** Sorteio com semente fixa: a mesma frase que falhou ontem falha hoje. */
function sorteio(s: number): () => number {
  return () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 2 ** 32);
}
const NOMES = ['losartana', 'amoxicilina', 'dipirona', 'prednisona', 'sertralina', 'Rivotril', 'omeprazol', 'ibuprofeno', 'metformina', 'clonazepam', 'loratadina', 'furosemida', 'azitromicina', 'tramadol'];
const TAMANHOS = [' 50 mg', ' 500mg', ' 20 mg', ' 1 g', ' 2,5 mg', ''];
const QUANTOS = ['1 comprimido', '1cp', '2 cp', '1/2 cp', '½ comprimido', '1/4 de comprimido', '1 e 1/2 comprimido', 'meio comprimido', '1 cápsula', '20 gotas', '5 ml', ''];
const RITMOS = ['8/8h', '12/12h', '6/6', 'de 4 em 4 horas', '1x ao dia', '2x/d', '3x/dia', 'à noite', 'de manhã e à noite', 'às 8h e às 20h', 'às 7h, 13h e 21h', '', 'de 4/6h', 'a cada 4 a 6 horas'];
const PRAZOS = ['por 7 dias', '5 dias', '10d', 'por 2 semanas', 'uso contínuo', ''];
const RUIDO = ['', '', '', ', iniciar 03/01', ', a partir de 08/08', ' até 12/01', ', começar em 06/06', ', PA 13/8', ' se PA > 16/10', ', meta 12/12', ' (PA 130/80 hoje)', ', 50 mg/kg/dia', ', 10 mg/kg/dose', ', exame dia 04/04'];
const VERBOS = ['Prescrevo ', 'Receito ', 'Inicio ', 'Deixo receita de ', 'Vou passar ', 'Dou ', 'Receitado ', 'Associo ', 'CD: ', 'Receita: ', 'Conduta:\n', 'Receita:\n', ''];
const ENTRE = [' e ', ', ', '; ', ' + ', '\n', '. ', ' mais '];

describe('propriedade', () => {
  it('em milhares de frases, nenhum remédio nem número some calado', () => {
    const r = sorteio(20270101), um = <T,>(l: T[]): T => l[Math.floor(r() * l.length)]!, erros: string[] = [];
    let lidos = 0;
    for (let n = 0; n < 6000; n++) {
      const verbo = um(VERBOS), quantos = 1 + Math.floor(r() * 3), liga = um(ENTRE), nomes = new Set<string>();
      while (nomes.size < quantos) nomes.add(um(NOMES));
      const ditos = [...nomes].map((nome) => {
        const corpo = [um(QUANTOS), um(RITMOS), um(PRAZOS)].filter(Boolean).join(' ');
        return { nome, t: `${nome}${um(TAMANHOS)} ${corpo}${um(RUIDO)}`.trim() };
      });
      const frase = verbo + ditos.map((x) => x.t).join(liga), l = leRemedios(frase);
      const visto = semAcento([...l.fora, ...l.naoLi].map((x) => x.trecho).join(' | '));
      for (const d of ditos) {
        const seu = l.itens.filter((i) => semAcento(i.nome).startsWith(semAcento(d.nome)));
        // Nome solto, sem dose, hora nem verbo que mande tomar, é conversa: só se cobra o que a frase manda tomar.
        const manda = /^(?:Presc|Receit|Deixo|Vou|Dou)/.test(verbo);
        if (!seu.length && !visto.includes(semAcento(d.nome)) && manda) erros.push(`sumiu ${d.nome}: ${frase}`);
        for (const i of seu) {
          lidos++;
          const tem = numeros(`${i.nome} ${i.como} ${visto}`), falta = numeros(d.t).filter((x) => { const k = tem.indexOf(x); if (k >= 0) tem.splice(k, 1); return k < 0; });
          if (falta.length) erros.push(`${d.nome} perdeu ${falta.join()}: ${frase} => ${i.nome} {${i.como}}`);
        }
      }
    }
    expect(erros.slice(0, 12)).toEqual([]);
    expect(lidos).toBeGreaterThan(5000);
  }, 120_000);
});
