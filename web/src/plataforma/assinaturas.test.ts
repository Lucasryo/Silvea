import { describe, expect, it } from 'vitest';
import { depoisDeDevolver, dizAumento, dizTroca, estado, OLHAR, pede, planoCom, resumeAssinantes, semResposta, valorVelho, type Assinante } from './assinaturas';
import { conta, quemFez } from './dados';

const um = (x: Partial<Assinante> = {}): Assinante => ({ clinica: 'c', nome: 'Lumiar', situacao: 'ativa', plano: 'Clínica', valor: 22200, valor_contrato: 22200, como: 'cartao', final: '4242', cobra_em: null, pago_ate: null, cancela_em: null, atrasada_desde: null, dias_atraso: 0, pode_leitura: false, leitura_em: null, so_leitura: false, a_mais: 0, troca: null, falhas: 0, visto_em: null, versao: 1, ...x });

describe('as assinaturas no painel', () => {
  it('pede alguém quem já pode ir para leitura e quem paga o valor antigo', () => {
    expect(pede(um())).toBe(false);
    expect(pede(um({ situacao: 'atrasada', dias_atraso: 9, pode_leitura: true }))).toBe(true);
    expect(pede(um({ situacao: 'atrasada', dias_atraso: 9, pode_leitura: true, leitura_em: '2027-01-04T06:00:00Z' }))).toBe(false);
    expect(pede(um({ valor_contrato: 33300 }))).toBe(true);
    expect(valorVelho(um({ situacao: 'cancelada', valor_contrato: 33300 }))).toBe(false);
  });
  it('só diz que o dinheiro volta quando o Stripe aceitou', () => {
    const p = (situacao: 'pedida' | 'feita' | 'recusada', em = '2027-01-02T10:00:00Z') => ({ valor: 100, situacao, porque: null, motivo: 'y', em });
    const com = (...pedidas: ReturnType<typeof p>[]): Assinante => um({ devolver: { pagas: [], pedidas } });
    expect(depoisDeDevolver(com(p('feita')))).toEqual({ t: 'não é mais cobrada, e o dinheiro volta no mesmo cartão', ruim: false });
    expect(depoisDeDevolver(com(p('pedida'))).t).not.toContain('volta');
    // Duas mensalidades pedidas juntas, e uma delas recusada: alguém ainda espera o dinheiro.
    const meia = com(p('feita'), p('recusada'));
    expect([depoisDeDevolver(meia).ruim, pede(meia)]).toEqual([true, true]);
    expect(depoisDeDevolver(meia).t).not.toMatch(/volta/);
    // Recusada antes, aceita depois: acabou.
    expect(pede(com(p('feita', '2027-01-03T10:00:00Z'), p('recusada')))).toBe(false);
  });
  it('uma parte devolvida pede que alguém olhe', () => {
    expect(pede(um({ olhar: 'parte' }))).toBe(true);
    expect(OLHAR.parte).toContain('Uma parte');
  });
  it('quem o Stripe não responde há três vezes também pede alguém', () => {
    expect(pede(um({ falhas: 2 }))).toBe(false);
    expect(semResposta(um({ falhas: 3 })) && pede(um({ falhas: 3 }))).toBe(true);
    expect(resumeAssinantes([um({ falhas: 4 }), um()])).toBe('1 sem resposta do Stripe.');
  });
  it('dinheiro que mexeu sem passar por aqui pede alguém, e o aumento avisado não', () => {
    expect([pede(um({ olhar: 'devolvida' })), pede(um({ olhar: null }))]).toEqual([true, false]);
    expect(pede(um({ devolver: { pagas: [], pedidas: [{ valor: 100, situacao: 'recusada', porque: 'x', motivo: 'y', em: '2027-01-02' }] } }))).toBe(true);
    const sobe = um({ valor_contrato: 33300, aumento: { de: 22200, para: 33300, em: '2027-02-02', avisados: 1 } });
    expect([pede(sobe), valorVelho(sobe)]).toEqual([false, false]);
    expect(dizAumento(sobe).replaceAll('\u00a0', ' ')).toBe('Passa a R$ 333 na primeira cobrança a partir de 02/02');
    expect(resumeAssinantes([um({ olhar: 'encerrada' }), um()])).toBe('1 com dinheiro para acertar.');
  });
  it('diz o estado com palavra, nunca só com cor', () => {
    expect(estado(um({ situacao: 'atrasada', dias_atraso: 1 })).t).toBe('Atrasada há 1 dia');
    expect(estado(um({ situacao: 'atrasada', so_leitura: true })).t).toBe('Só para leitura');
    expect(estado(um({ situacao: 'cancelada', atrasada_desde: '2027-01-02' })).t).toBe('Terminou em 02/01');
    expect(estado(um({ cancela_em: '2027-01-20' })).t).toBe('Cancelou, vale até 20/01');
  });
  it('conta as pessoas a mais e a troca que a clínica marcou', () => {
    expect(planoCom(um())).toBe('Clínica');
    expect(planoCom(um({ a_mais: 1 }))).toBe('Clínica, 1 pessoa a mais');
    expect(dizTroca(um())).toBe('');
    expect(dizTroca(um({ troca: { plano: 'Essencial', a_mais: 2, valor: 11100, em: '2027-01-20' } })).replaceAll('\u00a0', ' ')).toBe('Em 20/01 passa a Essencial, 2 pessoas a mais, por R$ 111');
  });
  it('resume começando pelo que espera decisão', () => {
    expect(resumeAssinantes([um()])).toBe('Todas em dia.');
    expect(resumeAssinantes([um({ situacao: 'atrasada', pode_leitura: true, dias_atraso: 8 }), um({ situacao: 'atrasada', dias_atraso: 2 })])).toBe('1 já pode ir para leitura, 2 atrasadas.');
  });
});
it('a auditoria conta o que se fez com a assinatura', () => {
  const diz = (acao: string, detalhe: Record<string, unknown>): string => conta({ id: '1', quando: '2027-01-03T12:00:00Z', acao, quem: null, clinica: null, detalhe }, []).replaceAll('\u00a0', ' ');
  expect(diz('mexeu_assinatura', { faz: 'valor', de: 22200, para: 33300 })).toBe('passou a cobrar R$ 333, no lugar de R$ 222');
  expect(diz('mexeu_assinatura', { faz: 'leitura', aviso: 'Falta pagar' })).toBe('marcou para ficar só para leitura, se não pagar: Falta pagar');
  expect(diz('mexeu_assinatura', { faz: 'devolve', valor: 22200, motivo: 'Pediu no segundo dia' })).toBe('parou de cobrar e pediu a devolução de R$ 222: Pediu no segundo dia');
  expect(diz('marcou_aumento', { de: 22200, para: 33300, em: '2027-02-02' })).toBe('marcou o preço para passar de R$ 222 a R$ 333, a partir de 02/02');
  expect(diz('parou_por_devolucao', {})).toBe('parou de cobrar, porque a mensalidade foi devolvida inteira');
  expect(diz('escreveu_nota', { mes: '2027-01-01', para: '15' })).toBe('escreveu a nota 15, de janeiro');
  expect(diz('trocou_email_da_compra', { de: 'a@b.c', para: 'd@e.f', motivo: 'Errou' })).toBe('trocou o e-mail da compra de a@b.c para d@e.f: Errou');
  expect(diz('assinatura_mudou', { de: 'ativa', para: 'atrasada' })).toBe('viu a assinatura mudar: era em dia, agora está atrasada');
  const foto = (assinatura: string, situacao: string, cobra = 22200): object => ({ assinatura, situacao, cobra, plano: 'clinica', valor: 22200, aviso: null });
  expect(diz('assinatura_mudou', { de: foto('atrasada', 'suspensa'), para: foto('ativa', 'ativa') })).toBe('viu a assinatura mudar: era atrasada, agora está em dia, e devolveu a clínica, porque o pagamento entrou');
  expect(diz('assinatura_mudou', { de: foto('ativa', 'ativa'), para: foto('ativa', 'ativa', 33300) })).toBe('viu a assinatura passar a R$ 333');
  expect(diz('assinatura_mudou', { de: foto('ativa', 'ativa'), para: foto('ativa', 'ativa') })).toBe('acertou o contrato com o que o Stripe disse');
  const troca = (de: [string, number, number], para: [string, number, number], em: string | null): string => diz('trocou_plano', { em, ...Object.fromEntries([['de', de], ['para', para]].map(([k, v]) => [k, { plano: v![0], a_mais: v![1], valor: v![2] }])) });
  expect(troca(['Clínica', 0, 22200], ['Rede', 2, 33300], null)).toBe('trocou o plano Clínica por Rede com 2 pessoas a mais, de R$ 222 para R$ 333 por mês');
  expect(troca(['Clínica', 0, 22200], ['Clínica', 1, 33300], null)).toBe('passou de nenhuma para 1 pessoa a mais no plano Clínica, de R$ 222 para R$ 333 por mês');
  expect(troca(['Rede', 0, 33300], ['Essencial', 0, 11100], '2027-01-20')).toBe('marcou para 20/01 trocar o plano Rede por Essencial, de R$ 333 para R$ 111 por mês');
  expect(troca(['Clínica', 2, 33300], ['Clínica', 0, 22200], '2027-01-20')).toBe('marcou para 20/01 passar de 2 para nenhuma pessoa a mais no plano Clínica, de R$ 333 para R$ 222 por mês');
  expect(quemFez({ quem: null, acao: 'trocou_plano' })).toBe('A própria clínica');
  expect(diz('mudou_provedor', { ligado: true, qual: 'cobranca' })).toBe('mudou a cobrança da Silvea');
  expect(diz('mudou_provedor', { ligado: true, qual: 'nuvem-safeid' })).toBe('mudou a credencial de certificado em nuvem da Silvea');
  expect(diz('mudou_provedor', { ligado: false, qual: 'email' })).toBe('desligou o correio da Silvea');
});
