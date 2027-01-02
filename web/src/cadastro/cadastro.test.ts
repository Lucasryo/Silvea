import { describe, expect, it } from 'vitest';
import { cep, cnpj, cnpjOuCpf, deLugar, estadoDosColegas, faltaNoPapel, lugarVazio, nomeDoCampo, numaLinha, quemE } from './campos';
import { comoEra, pedidoDe } from './grava';
import { leEndereco } from './endereco';

describe('endereço numa linha', () => {
  it('lê do jeito que se fala e do jeito que se cola', () => {
    expect(leEndereco('Rua das Acácias 120 ap 4, Centro, São Paulo SP, 01310-100')).toEqual({ rua: 'Rua das Acácias', numero: '120', complemento: 'ap 4', bairro: 'Centro', cidade: 'São Paulo', uf: 'SP', cep: '01310100' });
    expect(leEndereco('Av. Brasil, 2000, sala 12, Jardim América, Campinas/SP CEP 13000000')).toEqual({ rua: 'Av. Brasil', numero: '2000', complemento: 'sala 12', bairro: 'Jardim América', cidade: 'Campinas', uf: 'SP', cep: '13000000' });
    expect(leEndereco('Rua 7, 45\nVila Nova\nRecife - PE')).toEqual({ rua: 'Rua 7', numero: '45', bairro: 'Vila Nova', cidade: 'Recife', uf: 'PE' });
  });
  it('não inventa: o que não veio fica de fora', () => {
    expect(leEndereco('Rua do Sol s/n')).toEqual({ rua: 'Rua do Sol', numero: 'S/N' });
    expect(leEndereco('Rua do Sol, 10, Boa Vista')).toEqual({ rua: 'Rua do Sol', numero: '10', bairro: 'Boa Vista' });
    expect(leEndereco('')).toEqual({});
    expect(leEndereco('Rua Bela, 3, Santos, sp')).toMatchObject({ cidade: 'Santos', uf: 'SP' });
  });
  it('não toma palavra de duas letras por estado', () => {
    expect(leEndereco('Rua Marquês de Sá, 10')).toEqual({ rua: 'Rua Marquês de Sá', numero: '10' });
  });
});
describe('fichas', () => {
  it('escreve como no papel', () => {
    expect(cep('01310100')).toBe('01310-100');
    expect(cnpj('12abc34501de35')).toBe('12.ABC.345/01DE-35');
    expect(cnpjOuCpf('11144477735')).toBe('111.444.777-35');
    expect(cnpjOuCpf('111.444.777-351')).toBe('11.144.477/7351');
    expect(cnpjOuCpf('12abc')).toBe('12.ABC');
    expect(numaLinha({ rua: 'Rua do Sol', numero: '10', cidade: 'Recife', uf: 'PE', cep: '50000000' })).toBe('Rua do Sol, 10, Recife PE, CEP 50000-000');
    expect(numaLinha({ cep: '50000000' })).toBe('');
    expect(quemE({ emergencia_nome: 'Lia Coelho', emergencia_parentesco: 'Filha' }, 'emergencia')).toBe('Lia Coelho, filha');
    expect(nomeDoCampo('ibge')).toBe('código do município');
    expect(nomeDoCampo('cep')).toBe('CEP');
  });
});
it('mudar o nome da clínica leva o papel inteiro, para não apagar o resto', () => {
  const f = { versao: 4, nome: 'Lumiar', subtitulo: 'Clínica integrada', endereco: 'Rua Exemplo, 1', cnpj: '11222333000181', cnes: null, telefone: '(11) 90000-0100', rua: 'Rua Exemplo', faltam: {} };
  expect(pedidoDe('/clinica/dados', f, { nome: 'Lumiar Sul' })).toEqual({ metodo: 'PUT', corpo: { versao: 4, nome: 'Lumiar Sul', subtitulo: 'Clínica integrada', endereco: 'Rua Exemplo, 1', cnpj: '11222333000181', cnes: null, telefone: '(11) 90000-0100' } });
  expect(pedidoDe('/clinica/dados', f, { cnes: '1234567' })).toEqual({ metodo: 'PATCH', corpo: { versao: 4, cnes: '1234567' } });
  expect(pedidoDe('/pacientes/x/ficha', f, { nome: 'Ana' }).metodo).toBe('PATCH');
});

describe('o que o papel usa da ficha', () => {
  it('manda só a parte do endereço que mudou, e vazio apaga', () => {
    const era = { rua: 'Rua das Flores', numero: '10', cidade: 'São Paulo', uf: 'SP' };
    const v = { ...lugarVazio(era), numero: '12', cidade: '' };
    expect(deLugar(v, era)).toEqual({ numero: '12', cidade: null });
    expect(deLugar(lugarVazio(era), era)).toEqual({});
  });
  it('falta endereço sem rua ou sem cidade, e do CPF quem diz é o servidor', () => {
    expect(faltaNoPapel({ versao: 1, faltam: { documento: ['cpf'] }, rua: 'Rua das Flores' })).toEqual({ cpf: true, lugar: true });
    expect(faltaNoPapel({ versao: 1, faltam: { documento: [] }, rua: 'Rua das Flores', cidade: 'Santos' })).toEqual({ cpf: false, lugar: false });
  });
});

it('o estado do registro novo é o da maioria dos colegas, e sem maioria fica em branco', () => {
  expect(estadoDosColegas(['CRM 123456 SP', null, 'COREN 112233 SP', 'CRM 1 MG'])).toBe('SP');
  expect(estadoDosColegas(['CRM 1 SP', 'CRM 2 MG'])).toBe('');
  expect(estadoDosColegas([null])).toBe('');
});

it('desfazer a troca do CNPJ devolve o número e o dia que ele tinha', () => {
  const f = { versao: 4, cnpj: '11222333000181', cnpj_desde: '2026-07-01', ja_recebeu: true, faltam: {} };
  expect(comoEra(f, { cnpj: '11444777000161', cnpj_desde: '2026-12-01' })).toEqual({ cnpj: '11222333000181', cnpj_desde: 'sempre' });
  expect(comoEra(f, { cnpj_desde: '2026-12-01' })).toEqual({ cnpj_desde: '2026-07-01' });
  expect(comoEra({ ...f, cnpj_desde: null }, { cnpj_desde: '2026-12-01' })).toEqual({ cnpj_desde: 'sempre' });
  expect(comoEra({ versao: 1, cnpj: null, faltam: {} }, { cnpj: '11444777000161' })).toEqual({ cnpj: null });
});
