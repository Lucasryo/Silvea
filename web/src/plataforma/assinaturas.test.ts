import { describe, expect, it } from 'vitest';
import { estado, pede, resumeAssinantes, valorVelho, type Assinante } from './assinaturas';
import { conta } from './dados';

const um = (x: Partial<Assinante> = {}): Assinante => ({ clinica: 'c', nome: 'Lumiar', situacao: 'ativa', plano: 'Clínica', valor: 22200, valor_contrato: 22200, como: 'cartao', final: '4242', cobra_em: null, pago_ate: null, cancela_em: null, atrasada_desde: null, dias_atraso: 0, pode_leitura: false, leitura_em: null, so_leitura: false, falhas: 0, visto_em: null, versao: 1, ...x });

describe('as assinaturas no painel', () => {
  it('pede alguém quem já pode ir para leitura e quem paga o valor antigo', () => {
    expect(pede(um())).toBe(false);
    expect(pede(um({ situacao: 'atrasada', dias_atraso: 9, pode_leitura: true }))).toBe(true);
    expect(pede(um({ situacao: 'atrasada', dias_atraso: 9, pode_leitura: true, leitura_em: '2027-01-04T06:00:00Z' }))).toBe(false);
    expect(pede(um({ valor_contrato: 33300 }))).toBe(true);
    expect(valorVelho(um({ situacao: 'cancelada', valor_contrato: 33300 }))).toBe(false);
  });
  it('diz o estado com palavra, nunca só com cor', () => {
    expect(estado(um({ situacao: 'atrasada', dias_atraso: 1 })).t).toBe('Atrasada há 1 dia');
    expect(estado(um({ situacao: 'atrasada', so_leitura: true })).t).toBe('Só para leitura');
    expect(estado(um({ situacao: 'cancelada', atrasada_desde: '2027-01-02' })).t).toBe('Terminou em 02/01');
    expect(estado(um({ cancela_em: '2027-01-20' })).t).toBe('Cancelou, vale até 20/01');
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
  expect(diz('assinatura_mudou', { de: 'ativa', para: 'atrasada' })).toBe('viu a assinatura mudar: era em dia, agora está atrasada');
  const foto = (assinatura: string, situacao: string, cobra = 22200): object => ({ assinatura, situacao, cobra, plano: 'clinica', valor: 22200, aviso: null });
  expect(diz('assinatura_mudou', { de: foto('atrasada', 'suspensa'), para: foto('ativa', 'ativa') })).toBe('viu a assinatura mudar: era atrasada, agora está em dia, e devolveu a clínica, porque o pagamento entrou');
  expect(diz('assinatura_mudou', { de: foto('ativa', 'ativa'), para: foto('ativa', 'ativa', 33300) })).toBe('viu a assinatura passar a R$ 333');
  expect(diz('assinatura_mudou', { de: foto('ativa', 'ativa'), para: foto('ativa', 'ativa') })).toBe('acertou o contrato com o que o Stripe disse');
  expect(diz('mudou_provedor', { ligado: true, qual: 'cobranca' })).toBe('mudou a cobrança da Silvea');
  expect(diz('mudou_provedor', { ligado: false, qual: 'email' })).toBe('desligou o correio da Silvea');
});
