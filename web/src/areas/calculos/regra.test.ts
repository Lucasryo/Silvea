import { describe, expect, it } from 'vitest';
import { faltas } from '../../atendimento/evolucao';
import { entende } from '../../atendimento/le';
import { aindaVencidos, ditos, naMargemAsContas, oQueFalta, mesa, origem, paraGuardar, semBriga, semVencidos, valoresDitos, vence } from './regra';
import type { Calculo, Falta, Usou } from './tipos';

const HOJE = '2026-12-21';
const le = (t: string): Record<string, unknown> => valoresDitos(ditos(t, HOJE));
const campo = { tipo: 'numero' as const, min: 0, max: 500, casas: 2 };
const usou = (x: Partial<Usou>): Usou => ({ ...campo, id: 'peso', nome: 'Peso', unidade: 'kg', ficha: 'antropometria', valor: 72, texto: '72', de: 'ficha', em: '2026-12-01', velho: null, ...x });
const falta = (x: Partial<Falta>): Falta => ({ ...campo, id: 'altura', nome: 'Altura', unidade: 'cm', ficha: 'antropometria', porque: null, opcional: false, ...x });
const conta = (x: Partial<Calculo>): Calculo => ({ id: 'imc', nome: 'IMC', metodo: '', resultado: { valor: 24, texto: '24,0', unidade: 'kg/m²' }, mais: [], usou: [], falta: [], nao_vale: null, avisos: [], regua: null, formula: '', fonte: { texto: '', url: '' }, ressalva: '', frase: null, no_tempo: [], ...x });

describe('o que o texto diz', () => {
  it('lê o número colado no nome', () => {
    expect(le('Creatinina 1,4. Peso 72,5 kg, altura 1,62 m.')).toEqual({ creatinina: 1.4, peso: 72.5, altura: 162 });
    expect(le('Pesa 80, mede 175 cm')).toEqual({ peso: 80, altura: 175 });
    expect(le('CREATININA SÉRICA: 0.9 mg/dL')).toEqual({ creatinina: 0.9 });
    expect(le('andou 420 metros sem parar')).toEqual({ distancia: 420 });
  });
  it('não lê o que é de outro, de outro dia ou outra medida', () => {
    for (const t of ['A mãe pesa 80 kg', 'peso ideal 60 kg', 'perdeu 3 kg', 'peso 3 kg a menos', 'peso 80 kg em março', 'peso ao nascer 3,2 kg', 'peso 3200 g', 'pressão 120/80', 'creatinina 106 umol/L', 'creatinina 1,2 mg/dL de 24/11/2026', 'creatinina urinária 90', 'altura do joelho 40 cm']) expect(le(t), t).toEqual({});
  });
  it('sem ano, a menstruação é a última que já passou', () => {
    expect(le('DUM 10/08')).toEqual({ dum: '2026-08-10' });
    expect(le('DUM: 28/12')).toEqual({ dum: '2025-12-28' });
    expect(le('Última menstruação em 05/10/26')).toEqual({ dum: '2026-10-05' });
    expect(le('DUM 31/02')).toEqual({});
  });
  it('a frase que a própria conta escreveu não vira número novo', () => {
    expect(le('Filtração glomerular estimada 54 mL/min/1,73 m², por CKD-EPI 2021 (creatinina 1,2 mg/dL de 24/11/2026). Categoria G3a da KDIGO, 45 a 59.')).toEqual({});
    for (const t of ['Filtração glomerular estimada 54 mL/min/1,73 m², por CKD-EPI 2021 (creatinina 1,2 mg/dL de 24/11/2026).', 'IMC 24,2 kg/m² (peso 70 kg de 12/12/2026, altura 170 cm).', 'Superfície corporal 1,82 m², por Mosteller (peso 70 kg, altura 170 cm).', 'Idade gestacional 19 semanas, pela última menstruação em 10/08/2026. Parto provável em 17/05/2027.']) expect(entende(t), t).toEqual([]);
  });
});

describe('na margem', () => {
  it('põe a conta pronta ao lado da frase, uma vez só', () => {
    const l = ditos('Peso 72 kg. Altura 173 cm. IMC bom.', HOJE);
    expect(naMargemAsContas(l, [conta({})])).toEqual([{ chave: 'conta:imc', tipo: 'conta', de: 0, ate: 10, titulo: 'IMC', texto: 'imc', sub: '24,0 kg/m²', feito: false }]);
    expect(naMargemAsContas(l, [conta({ frase: 'IMC 24.' })], 'Peso 72. IMC 24.')[0]?.feito).toBe(true);
  });
  it('só cobra o que falta de quem chamou a conta pelo nome', () => {
    const c = conta({ resultado: null, falta: [falta({})] });
    expect(naMargemAsContas(ditos('Peso 72 kg', HOJE), [c])).toEqual([]);
    expect(naMargemAsContas(ditos('Calcular IMC', HOJE), [c])[0]?.sub).toBe('Falta altura');
    expect(naMargemAsContas(ditos('Calcular IMC', HOJE), [conta({ nao_vale: 'Não vale.' })])).toEqual([]);
  });
  it('não divide a frase com quem já estava, nem conta como falta para encerrar', () => {
    expect(semBriga([{ de: 0, ate: 10 }], [{ de: 5, ate: 8 }, { de: 12, ate: 20 }])).toEqual([{ de: 0, ate: 10 }, { de: 12, ate: 20 }]);
    expect(faltas('IMC bom', naMargemAsContas(ditos('IMC bom', HOJE), [conta({})]))).toEqual([]);
  });
});

describe('a mesa', () => {
  it('junta os números sem repetir, e o que tem valor ganha do que falta', () => {
    const l = mesa([conta({ falta: [falta({ id: 'peso', nome: 'Peso' })] }), conta({ usou: [usou({})], falta: [falta({})] }), conta({ nao_vale: 'x', falta: [falta({ id: 'dum' })] })]);
    expect(l.map((x) => [x.id, 'valor' in x])).toEqual([['peso', true], ['altura', false]]);
    expect(oQueFalta(conta({ falta: [falta({}), falta({ nome: 'Peso' }), falta({ nome: 'Dia', opcional: true })] }))).toBe('Falta altura e peso');
  });
  it('diz de onde veio, e o velho avisa', () => {
    expect(origem(usou({}), false)).toBe('Ficha, 01/12/26');
    expect(origem(usou({ velho: 'há 8 meses' }), false)).toBe('Ficha, há 8 meses');
    expect(origem(usou({ de: 'agora', em: null }), true)).toBe('Do texto');
    expect(origem(usou({ de: 'cadastro', em: null }), false)).toBe('Do cadastro');
  });
  it('só guarda o digitado que tem ficha, e ultrassom inteiro', () => {
    const g = { ficha: 'gestacao', de: 'agora' as const };
    expect([...paraGuardar([conta({ usou: [usou({ de: 'agora' }), usou({ id: 'altura' }), usou({ id: 'creatinina', ficha: null, de: 'agora' })] })])]).toEqual([['antropometria', { peso: 72 }]]);
    expect(paraGuardar([conta({ usou: [usou({ ...g, id: 'us_semanas', valor: 9 })] })]).size).toBe(0);
    expect(paraGuardar([conta({ usou: [usou({ ...g, id: 'us_semanas', valor: 9 }), usou({ ...g, id: 'us_dia', valor: '2026-10-10' })] })]).get('gestacao')).toEqual({ us_semanas: 9, us_dia: '2026-10-10' });
  });
});

describe('a correção guardada', () => {
  const v = { dum: { dito: '2026-08-10', guardado: '2026-08-15' } };
  it('não perde para o texto antigo, e perde para o texto que mudou', () => {
    expect(semVencidos({ dum: '2026-08-10', peso: 64 }, v)).toEqual({ peso: 64 });
    expect(semVencidos({ dum: '2026-08-12' }, v)).toEqual({ dum: '2026-08-12' });
  });
  it('a gestação que terminou não volta pela data que ficou no texto', () => {
    expect(vence({ dum: '2026-08-10', peso: 64 }, { dum: '2026-08-15', peso: 64 })).toEqual(v);
    const f = vence({ dum: '2026-08-10' }, { terminou: '2026-12-20' });
    expect(semVencidos({ dum: '2026-08-10' }, aindaVencidos(f, [conta({})], {}))).toEqual({});
  });
  it('desfeita, devolve a vez ao texto', () => {
    const com = (valor: string): Calculo[] => [conta({ usou: [usou({ id: 'dum', tipo: 'dia', valor })] })];
    expect(aindaVencidos(v, com('2026-08-15'), {})).toBe(v);
    expect(aindaVencidos(v, com('2026-08-01'), {})).toEqual({});
    expect(aindaVencidos(v, com('2026-08-20'), { dum: '2026-08-20' })).toBe(v);
  });
});
