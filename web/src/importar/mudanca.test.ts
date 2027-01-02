import { expect, test } from 'vitest';
import { caladas, faltaDizer, outrasDe, dizProva, dizValores, duvidas, entram, fechou, GUIAS, guiaDe, nivel, OUTRO, parece, quantas, resumo, trabalhando, vaoEntrar, type Mudanca, type Parte, type ParteProvada, type Prova } from './mudanca';

const parte = (p: Partial<Parte>): Parte => ({ id: 'a', tipo: 'pacientes', nome: 'Pacientes', arquivo: 'a.csv', folha: '', situacao: 'conferida', total: 10, andou: 0, certeza: 90, colunas: [], faltam: [], contas: { nova: 6, completa: 2, erro: 1, repete: 1 }, sistema: null, escondida: false, ...p });
const mudanca = (m: Partial<Mudanca>): Mudanca => ({ id: 'm', fonte: 'X', situacao: 'conferida', criada_por: 'S', criada_em: '', pronta_em: null, desfeita_em: null, versao: 1, contas_arquivos: { total: 1, chegando: 0, lidos: 1, recusados: 0, tamanho: 1 }, arquivos: [], partes: [], sem_dono: { profissional: [], tipo: [] }, equipe: [], tipos_atendimento: [], parecidas: { quantas: 0, itens: [] }, tipos: [], vista: { pacientes: [], horarios: [] }, ...m });
const provada = (p: Partial<ParteProvada>): ParteProvada => ({ id: 'a', tipo: 'financeiro', nome: 'Dinheiro', arquivo: 'a.csv', folha: '', veio: 4, entrou: 3, ja: 0, completou: 0, fora: 1, olhadas: 3, certas: 3, bate: true, motivos: null, valor: null, no_caixa: null, ...p });

test('diz o que cada lista é e quanto confia nisso', () => {
  expect(quantas(1204, 'pacientes')).toBe('1.204 pacientes');
  expect(quantas(1, 'evolucoes')).toBe('1 evolução');
  expect(vaoEntrar(parte({}))).toBe(8);
  expect([entram(['1 paciente']), entram(['1.204 pacientes']), entram(['1 paciente', '2 exames'])]).toEqual(['Vai entrar 1 paciente.', 'Vão entrar 1.204 pacientes.', 'Vão entrar 1 paciente e 2 exames.']);
  expect(parece(parte({ sistema: 'Prontuário Verde' }))).toBe('Formato do Prontuário Verde');
  expect(parece(parte({ certeza: 40 }))).toBe('Confira se é isto mesmo');
  expect(parece(parte({ folha: 'agenda' }))).toContain('ganha ficha');
});

test('só pergunta o que não dá para saber sozinha', () => {
  const m = mudanca({
    partes: [parte({}), parte({ id: 'b', tipo: 'fora' }), parte({ id: 'c', faltam: ['Nome'] }), parte({ id: 'd', certeza: 50 }), parte({ id: 'e', tipo: 'arquivos', certeza: 0 }), parte({ id: 'f', folha: 'agenda', certeza: 0 })],
    sem_dono: { profissional: [{ nome: 'Dr. Rui', quantas: 3 }], tipo: [] },
  });
  expect(duvidas(m).map((d) => (d.q === 'parte' ? d.diz : d.n.nome))).toEqual(['O que é esta lista?', 'Não achei nome', 'É mesmo pacientes?', 'Dr. Rui']);
  expect(duvidas(mudanca({ partes: [parte({})] }))).toEqual([]);
  const calada = parte({ colunas: [{ nome: 'Empolou com', campo: null, exemplos: [], pergunta: true }, { nome: 'MUC', campo: 'remedios', exemplos: [], pergunta: false }] });
  expect([caladas(calada), duvidas(mudanca({ partes: [calada] })).map((d) => d.q === 'parte' && d.diz)]).toEqual([1, ['Há uma coluna que não reconheci']]);
});

test('a gota enche conforme o trabalho anda', () => {
  expect(nivel(mudanca({ situacao: 'chegando' }), 0.4)).toBe(0.4);
  expect(nivel(mudanca({ situacao: 'entrando', partes: [parte({ situacao: 'entrando', andou: 5 }), parte({ situacao: 'pronta', andou: 30 })] }), null)).toBe(0.75);
  // A que ainda espera a vez traz a conta do passo de antes.
  expect(nivel(mudanca({ situacao: 'entrando', partes: [parte({ situacao: 'entrando', andou: 5 }), parte({ andou: 10 })] }), null)).toBe(0.25);
  expect(nivel(mudanca({ situacao: 'pronta' }), null)).toBe(1);
  expect(trabalhando('chegando')).toBe(false);
  expect(trabalhando('provando')).toBe(true);
});

test('a prova fala em português e soma certo', () => {
  expect(resumo([{ tipo: 'pacientes', n: 2 }, { tipo: 'pacientes', n: 3 }, { tipo: 'indice', n: 9 }, { tipo: 'agenda', n: 0 }])).toEqual(['5 pacientes']);
  expect(dizProva(provada({}))).toBe('3 entraram, 1 ficou de fora');
  expect(dizProva(provada({ entrou: 0, fora: 0 }))).toBe('Nada novo');
  expect(dizValores(provada({ valor: { entrou: 85_000, erro: 10_000 }, no_caixa: 85_000 })).replace(/\s/g, ' ')).toBe('Vieram R$ 950. Entraram R$ 850, e o caixa soma R$ 850. Ficaram de fora R$ 100.');
  const p = { partes: [provada({}), provada({ bate: false })] } as Prova;
  expect(fechou(p)).toBe(false);
});

test('o guia acha o sistema pelo nome e não inventa caminho', () => {
  expect(guiaDe(' iclinic ')).toBe(GUIAS[0]);
  expect(guiaDe('Sistema do vizinho')).toBe(OUTRO);
  for (const t of [...GUIAS, OUTRO].flatMap((g) => [...g.passos, g.dica ?? ''])) expect(t).not.toMatch(/[—–!]|senha/);
});

test('quem pode ser a mesma pessoa espera a resposta, e vai só quem é outra', () => {
  const de = { quantas: 2, itens: [{ parte: 'a', linha: 3, nome: 'Bia', porque: '' }, { parte: 'b', linha: 3, nome: 'Caio', porque: '' }] };
  expect([faltaDizer(undefined, { todas: null, uma: {} }), outrasDe({ quantas: 0, itens: [] }, { todas: null, uma: {} })]).toEqual([false, {}]);
  expect([faltaDizer(de, { todas: null, uma: { 'a:3': true } }), faltaDizer(de, { todas: null, uma: { 'a:3': true, 'b:3': false } }), faltaDizer(de, { todas: false, uma: {} })]).toEqual([true, false, false]);
  expect(faltaDizer({ ...de, quantas: 300 }, { todas: null, uma: { 'a:3': true, 'b:3': false } })).toBe(true);
  expect(outrasDe(de, { todas: null, uma: { 'a:3': true, 'b:3': false } })).toEqual({ outras: [{ parte: 'a', linha: 3 }] });
  expect([outrasDe(de, { todas: true, uma: {} }), outrasDe(de, { todas: false, uma: { 'b:3': true } })]).toEqual([{ outras: true }, { outras: [{ parte: 'b', linha: 3 }] }]);
});
