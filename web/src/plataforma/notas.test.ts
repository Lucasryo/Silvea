import { describe, expect, it } from 'vitest';
import { deQuem, documentoDe, outroMes, resumeNotas, type NotaDoMes } from './notas';

const um = (x: Partial<NotaDoMes> = {}): NotaDoMes => ({ id: 'c', nome: 'Lumiar', valor: 11100, em: '2027-01-05', numero: null, nota_em: null, nota_valor: null, nota_cancelada_em: null, de: { documento: '52998224725', nome: 'Sofia Lins', cep: '01310100', endereco: 'Avenida Paulista', numero: '1000', complemento: null, bairro: 'Bela Vista', cidade: 'São Paulo', uf: 'SP' }, estado: 'falta', ...x });

describe('a nota da mensalidade', () => {
  it('anda de mês em mês, virando o ano', () => {
    expect([outroMes('2027-01', -1), outroMes('2026-12', 1), outroMes('2027-05', 1)]).toEqual(['2026-12', '2027-01', '2027-06']);
  });
  it('escreve CPF e CNPJ, também o novo com letra', () => {
    expect(documentoDe('52998224725')).toBe('CPF 529.982.247-25');
    expect(documentoDe('12ABC34501DE35')).toBe('CNPJ 12.ABC.345/01DE-35');
  });
  it('copia tudo o que a prefeitura pede', () => {
    expect(deQuem(um(), 'janeiro de 2027').replaceAll('\u00a0', ' ')).toBe('Sofia Lins\nCPF 529.982.247-25\nAvenida Paulista, 1000\nBela Vista, São Paulo, SP. CEP 01310-100\nUso do sistema Silvea em janeiro de 2027: R$ 111');
    expect(deQuem(um({ de: null }), 'janeiro de 2027')).toBe('');
  });
  it('resume começando pelo que tem prazo na prefeitura', () => {
    expect(resumeNotas([um({ estado: 'cancelar' }), um(), um({ estado: 'sem_dados' })])).toBe('1 nota para cancelar, faltam 2 notas.');
    expect(resumeNotas([um()])).toBe('Falta 1 nota.');
    expect([resumeNotas([um({ estado: 'emitida' })]), resumeNotas([])]).toEqual(['Todas as notas do mês estão emitidas.', '']);
  });
});
