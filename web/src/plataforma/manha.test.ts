import { describe, expect, it } from 'vitest';
import type { Plano } from '../gestao/tipos';
import type { Assinante } from './assinaturas';
import type { Resumo } from './console';
import { espera, type Manha } from './manha';
import type { Venda } from './venda';

const r = (x: Partial<Resumo> = {}): Resumo => ({ incidentes: [], erros: { abertos: 0, novos: 0, voltaram: 0 }, pedidos: 0, atrasadas: 0, paradas: 0, ...x }) as Resumo;
const venda = (erro: string | null, porta = 'aberta'): Venda => ({ porta: { porta, teste_dias: 0, plano: 'a' }, planos: [{ id: 'a', nome: 'A', preco: 11100, pessoas: 1, pessoa_a_mais: 1 }], cobranca: { ligada: true, teste: false, usada_em: null, erro }, email: null, falhando: [] }) as Venda;
const paga = (nome: string, x: Partial<Assinante> = {}): Assinante => ({ clinica: nome, nome, situacao: 'ativa', valor: 100, valor_contrato: 100, pode_leitura: false, leitura_em: null, so_leitura: false, falhas: 0, ...x }) as Assinante;
const manha = (x: Partial<Manha> = {}) => espera({ r: r(), planos: [], venda: null, assinantes: [], chegando: [], ...x }, () => true);
const chave = 'a chave não serve: falta permissão nela em Products';

describe('o que espera o dono de manhã', () => {
  it('sem nada pendente, a fila é vazia', () => expect(manha()).toEqual([]));
  it('compra parada vem antes de tudo o que é do negócio, e a mesma chave não aparece duas vezes', () => {
    const l = manha({ venda: venda(chave), assinantes: [paga('Ipê', { falhas: 5, falhou_porque: chave })], r: r({ atrasadas: 2, paradas: 1, chamado_da_vez: 'c1' as never, chamados: { novos_sem_dono: 1, passaram_do_prazo: 0 } }) });
    expect(l.map((x) => x.h)).toEqual(['venda', 'cobranca/atrasadas', 'chamados/c1', 'uso/ordem=parada']);
    expect(l[0]!.s).toContain('Falta permissão na chave do Stripe');
  });
  it('compra parada passa na frente de alerta que só pede um olhar', () => {
    const i = (nivel: string) => ({ id: nivel, nivel, titulo: nivel, texto: '', abriu_em: new Date().toISOString(), assumido: false }) as Resumo['incidentes'][number];
    expect(manha({ venda: venda(chave), r: r({ incidentes: [i('olhar'), i('mal')] }) }).map((x) => x.h)).toEqual(['alertas/mal', 'venda', 'alertas/olhar']);
  });
  it('com a porta fechada, a chave ruim aparece pelo que faz às clínicas', () => {
    const [x] = manha({ venda: venda(chave, 'fechada'), assinantes: [paga('Ipê', { falhas: 3, falhou_porque: chave })] });
    expect(x).toMatchObject({ t: 'Falta permissão na chave do Stripe, em 1 clínica', h: 'assinaturas' });
  });
  it('plano à venda sem preço pede preço, e o que saiu do site não pede nada', () => {
    const p = (nome: string, no_site: boolean, preco: number) => ({ id: nome, nome, no_site, preco }) as Plano;
    expect(manha({ planos: [p('Um', true, 0), p('Dois', false, 0), p('Três', true, 100)] })).toMatchObject([{ t: 'O plano Um está no site sem preço', h: 'planos', faz: 'Pôr o preço' }]);
  });
  it('quem não paga aparece pelo nome, e a decisão é de uma pessoa', () => {
    const l = manha({ assinantes: ['A', 'B', 'C', 'D', 'E'].map((n) => paga(n, { pode_leitura: true })) });
    expect(l[0]).toMatchObject({ t: '5 clínicas não pagam há uma semana ou mais', faz: 'Decidir' });
    expect(l[0]!.s).toContain('A, B, C e mais 2');
  });
  it('alerta de defeito fala português, e não soma o mesmo defeito de novo', () => {
    const l = manha({ r: r({ erros: { abertos: 1, novos: 1, voltaram: 0 }, incidentes: [{ id: '1', nivel: 'olhar', titulo: 'Erro novo, 40 vezes até agora', texto: 'TypeError.', abriu_em: new Date().toISOString(), assumido: false, erro: { titulo: 'TypeError: x', onde: 'agenda', origem: 'tela' } }] }) });
    expect(l.map((x) => x.t)).toEqual(['Uma tela quebrou, na Agenda']);
  });
});
