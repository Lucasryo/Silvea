import { describe, expect, it } from 'vitest';
import { comecoDaCarta, comoEsta, corpoFicha, emperrou, estadoDe, faltas, grossura, lugarNo, naParte, prazoDa, quemVeio, repete, resumo, semOsSoltos, sessoes } from './regra';
import type { Aviso, Conta, Ficha, Glosa, Linha, LinhaDele, Numeros, Solta } from './tipos';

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

const dele = (m: Partial<LinhaDele>): LinhaDele => ({
  id: 'l', dia: '2026-12-03', paciente: { id: 'p', nome: 'Nair Coelho' }, servico: 'Consulta', profissional: 'Dra. Marina', valor: 100, recebido: 0, negado: 0, situacao: 'feito',
  compromisso_id: null, senha: null, enviada_em: null, protocolo: null, paga_ate: null, recebido_em: null, ...m,
});
const numeros = (m: Partial<Numeros>): Numeros => ({ de: '2026-12-01', ate: '2026-12-31', consultas: 0, pacientes: 0, faltas: 0, atendimentos: 0, faturado: 0, recebido: 0, em_aberto: 0, negado: 0, ticket_medio: null, dias_ate_pagar: null, dias_do_atendimento: null, fichas: 0, ...m });

describe('o extrato do convênio', () => {
  it('pago a menos está no que entrou e no que negaram, e não no que falta vir', () => {
    const x = dele({ situacao: 'pago', recebido: 80, negado: 20 });
    expect([naParte(x, 'recebido'), naParte(x, 'negado'), naParte(x, 'em_aberto'), naParte(x, null)]).toEqual([true, true, false, true]);
    expect(naParte(dele({ situacao: 'enviado' }), 'em_aberto')).toBe(true);
    expect(comoEsta(x, '2026-12-21').tom).toBe('atencao');
  });
  it('o dia prometido que passou chama atenção, o que ainda vem não', () => {
    expect(comoEsta(dele({ situacao: 'enviado', paga_ate: '2026-12-20' }), '2026-12-21')).toEqual({ t: 'Era até 20/12', tom: 'atencao' });
    expect(comoEsta(dele({ situacao: 'enviado', paga_ate: '2026-12-21' }), '2026-12-21')).toEqual({ t: 'Pagam até 21/12', tom: '' });
    expect(comoEsta(dele({ situacao: 'enviado' }), '2026-12-21').t).toBe('Enviado');
  });
  it('a frase começa pelo que falta vir', () => {
    expect(resumo(numeros({ faturado: 100000, em_aberto: 40000, recebido: 60000 }), 'em dezembro')).toMatch(/^Falta vir R\$\s400 de R\$\s1\.000 feitos em dezembro\.$/);
    expect(resumo(numeros({}), 'em dezembro')).toBe('Nada cobrado em dezembro.');
    expect(resumo(numeros({ faturado: 100, recebido: 100 }), 'em dezembro')).toBe('Tudo que foi feito em dezembro já entrou.');
    expect(resumo(numeros({ faturado: 100, negado: 100 }), 'em dezembro')).toContain('foram negados');
  });
  it('dois serviços no mesmo dia são uma visita, e quem vem mais aparece antes', () => {
    const q = quemVeio([dele({ dia: '2026-12-10' }), dele({ dia: '2026-12-03' }), dele({ dia: '2026-12-03', servico: 'Exame' }), dele({ paciente: { id: 'b', nome: 'Ana' } })]);
    expect(q.map((x) => [x.nome, x.dias, x.servicos])).toEqual([['Nair Coelho', ['2026-12-03', '2026-12-10'], ['Consulta', 'Exame']], ['Ana', ['2026-12-03'], ['Consulta']]]);
  });
  it('o dia cai no lugar certo do período', () => {
    expect([lugarNo('2026-12-01', '2026-12-01', '2026-12-31'), lugarNo('2026-12-16', '2026-12-01', '2026-12-31'), lugarNo('2027-01-09', '2026-12-01', '2026-12-31')]).toEqual([0, 50, 100]);
  });
});
describe('o vínculo', () => {
  it('visita parada por nome solto espera o nome ser ligado, com acento ou sem', () => {
    const s = (m: Partial<Solta>): Solta => ({ texto: 'Saúde Cedro', convenio_id: null, convenio: null, tipo_id: 't', tipo: 'Consulta', n: 1, procedimento_id: null, ...m });
    const v = [{ texto: 'saude cedro', fichas: 3, sugestao: null }];
    expect(semOsSoltos([s({}), s({ convenio_id: 'c' }), s({ texto: 'Outro' })], v)).toHaveLength(2);
  });
  it('guardar uma parte da ficha não apaga as outras', () => {
    const f = { versao: 3, tambem: ['Cedro'], contato: 'Lia', dia_entrega: 5, enviar_em: 30, contestar_em: null, responde_em: null, paga_em: 45, dias_uteis: false, cai_no_util: true, contrato_em: null, observacao: 'x', nome: 'Convênio Cedro' } as unknown as Ficha;
    const c = corpoFicha(f, { paga_em: 60 });
    expect(c).toEqual({ versao: 3, tambem: ['Cedro'], contato: 'Lia', dia_entrega: 5, enviar_em: 30, contestar_em: null, responde_em: null, paga_em: 60, dias_uteis: false, cai_no_util: true, contrato_em: null, observacao: 'x' });
  });
});
