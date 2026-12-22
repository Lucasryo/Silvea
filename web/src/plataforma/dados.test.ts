import { expect, test, vi } from 'vitest';
import type { ClinicaDaPlataforma, RegistroPlataforma } from '../gestao/tipos';
import { conta, noticia, slugDe, uso, type Somas } from './dados';

vi.stubGlobal('location', { host: 'painel.localhost:8094' });
const casa = (o: Partial<ClinicaDaPlataforma>): ClinicaDaPlataforma => ({ nome: 'Lumiar', situacao: 'ativa', usada_em: null, ...o }) as ClinicaDaPlataforma;
const somas = (o: Partial<Somas>): Somas => ({ implantacao: 0, ativa: 0, atencao: 0, suspensa: 0, encerrada: 0, ...o });

test('o título diz quem espera por você', () => {
  expect(noticia(somas({ ativa: 1, atencao: 1 }), [casa({}), casa({ nome: 'Aroeira', situacao: 'atencao' })])).toEqual({ titulo: '2 clínicas. Aroeira precisa de você.', sub: '1 pedindo atenção e 1 ativa.' });
  expect(noticia(somas({ ativa: 3 }), []).titulo).toBe('3 clínicas. Ninguém espera por você.');
  expect(noticia(somas({}), []).titulo).toBe('Nenhuma clínica ainda.');
});
test('clínica parada aparece; a que acabou de chegar não', () => {
  const agora = Date.parse('2026-12-21T15:00:00Z');
  expect(uso(casa({ usada_em: '2026-12-15T15:00:00Z' }), agora)).toEqual({ t: 'Parada há 6 dias', parada: true });
  expect(uso(casa({ usada_em: '2026-12-21T12:00:00Z' }), agora).t).toBe('Usada hoje');
  expect(uso(casa({}), agora).parada).toBe(false);
});
test('o endereço nasce do nome', () => {
  expect(slugDe('Clínica Ipê Amarelo')).toBe('ipe-amarelo');
  expect(slugDe('Aroeira & Filhos ')).toBe('aroeira-filhos');
  expect(slugDe('Clínica')).toBe('clinica');
});
test('o histórico conta só o que mudou', () => {
  const r = (de: object, para: object): RegistroPlataforma => ({ acao: 'mudou_contrato', detalhe: { de, para } }) as unknown as RegistroPlataforma;
  const b = { plano: 'essencial', situacao: 'implantacao', passo: 2, aviso: null };
  const planos = [{ id: 'essencial', nome: 'Essencial', preco: 1, usuarios_ate: 3 }, { id: 'rede', nome: 'Rede', preco: 2, usuarios_ate: 9 }];
  expect(conta(r(b, { ...b, passo: 3 }), planos)).toBe('foi para o passo 3, dados do sistema antigo');
  expect(conta(r(b, { ...b, passo: 5, situacao: 'ativa', plano: 'rede' }), planos)).toBe('passou de em implantação para ativa e trocou o plano Essencial por Rede');
  expect(conta(r(b, b), planos)).toBe('mudou o cadastro');
});
