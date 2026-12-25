import { describe, expect, it } from 'vitest';
import { comecoDaCarta, emperrou, estadoDe, faltas, grossura, prazoDa, repete, sessoes } from './regra';
import type { Aviso, Conta, Glosa, Linha } from './tipos';

const linha = (m: Partial<Linha>): Linha => ({ id: 'a', nome: 'Convênio Cedro', ativo: true, dia_entrega: 5, sem_prazo: false, feito: null, enviado: null, pago: null, negado: null, ...m });
const glosa = (m: Partial<Glosa>): Glosa => ({
  id: 'g', convenio: { id: 'a', nome: 'Convênio Cedro' }, paciente: { id: 'p', nome: 'Nair Coelho' }, servico: 'Consulta', codigo: null, profissional: 'Dra. Marina', dia: '2026-12-01', senha: null,
  protocolo: null, enviada_em: null, motivo: 'falta_senha', texto: null, valor: 40000, soube_em: '2026-12-20', contesta_ate: '2026-12-30', faltam: 9, situacao: 'aberta', recurso: null, recorreu_em: null,
  responde_ate: null, respondida_em: null, recuperado: 0, vezes: 1, vezes_voltou: 0, versao: 1, ...m,
});
const aviso = (m: Partial<Aviso>): Aviso => ({
  convenio: 'Convênio Cedro', convenio_id: 'a', dia: '2026-12-21', servico: 'Consulta', procedimento_id: 's', nao_cobra: false, validade: null, carteirinha: true, pede_senha: true, papel: null, feita: false, senha: null,
  autorizacao: null, pedida: false, venceu: null, falta: [], ...m,
});

describe('o que emperrou', () => {
  const feito = { n: 4, valor: 160000, passou: 0, perto: 0, primeiro: '2027-01-05', sem_senha: 0 };
  it('o prazo que passou vem antes da senha, e a senha antes do prazo que ainda há', () => {
    expect(emperrou(linha({ feito: { ...feito, passou: 1, sem_senha: 2 } }), 'feito')).toEqual({ t: '1 passou do prazo de enviar', tom: 'critico' });
    expect(emperrou(linha({ feito: { ...feito, sem_senha: 2 } }), 'feito')).toEqual({ t: '2 sem senha', tom: 'atencao' });
    expect(emperrou(linha({ feito }), 'feito')).toEqual({ t: 'enviar até 05/01', tom: '' });
  });
  it('sem prazo na ficha, diz isso em vez de inventar', () => {
    expect(emperrou(linha({ feito: { ...feito, primeiro: null } }), 'feito').t).toBe('entrega no dia 5');
    expect(emperrou(linha({ enviado: { n: 1, valor: 1, passou: 0, atrasado: 0, primeiro: null } }), 'enviado').t).toBe('sem prazo na ficha');
    expect(emperrou(linha({}), 'negado').t).toBe('');
  });
  it('o trilho engrossa com o dinheiro e nunca some', () => {
    expect([grossura(0, 100), grossura(1, 10000), grossura(10000, 10000)]).toEqual([3, 4, 14]);
  });
});
describe('a fila do que foi negado', () => {
  it('conta os dias', () => {
    expect(prazoDa(glosa({ faltam: 0 }))).toEqual({ t: 'Acaba hoje', tom: 'critico' });
    expect(prazoDa(glosa({ faltam: 1 }))).toEqual({ t: 'Falta 1 dia', tom: 'atencao' });
    expect(prazoDa(glosa({ faltam: -3 })).t).toBe('Passou há 3 dias');
    expect(prazoDa(glosa({ faltam: null })).t).toBe('Sem prazo na ficha');
    expect(prazoDa(glosa({ situacao: 'recuperada', recuperado: 30000 })).t.replace(/\s/g, ' ')).toBe('Voltou R$ 300');
  });
  it('só fala do motivo quando ele se repete', () => {
    expect(repete(glosa({}))).toBe('');
    expect(repete(glosa({ vezes: 4, vezes_voltou: 1 }))).toContain('4 vezes com Convênio Cedro');
  });
  it('a carta só diz o que está registrado', () => {
    expect(comecoDaCarta(glosa({}))).toBe('O atendimento de 01/12/2026 foi feito (consulta).');
    expect(comecoDaCarta(glosa({ senha: '8812' }))).toContain('senha 8812');
  });
});
it('a linha da lista mostra primeiro o que impede', () => {
  const c = { envia_ate: '2026-12-10', sem_senha: true, paga_ate: null, recebido_em: null } as Conta;
  expect(estadoDe(c, 'feito', '2026-12-21').tom).toBe('critico');
  expect(estadoDe({ ...c, envia_ate: null }, 'feito', '2026-12-21').t).toBe('Falta a senha');
});
describe('o aviso ao marcar', () => {
  it('fala da carteirinha no tempo certo', () => {
    expect(faltas(aviso({ falta: ['carteirinha_vencida'], validade: '2026-12-10' }))).toEqual(['Carteirinha venceu em 10/12/2026']);
    expect(faltas(aviso({ falta: ['senha'], pedida: true }))).toEqual(['Senha pedida, ainda sem resposta']);
  });
  it('conta as sessões', () => {
    const autorizacao = { id: 'x', descricao: 'Consulta', sessoes: 10, restam: 3, vence_em: '2027-01-20' };
    expect(sessoes(aviso({ autorizacao }))).toBe('Restam 3 sessões, contando esta, até 20/01');
    expect(sessoes(aviso({ autorizacao: { ...autorizacao, restam: 1 } }))).toBe('Esta é a última sessão autorizada, até 20/01');
    expect(sessoes(aviso({}))).toBe('');
  });
});
