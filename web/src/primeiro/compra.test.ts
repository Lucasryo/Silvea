import { expect, it } from 'vitest';
import { leEndereco } from '../cadastro/endereco';
import { daCompra } from './compra';

const n = { documento: '52998224725', nome: 'Lia Prado', cep: '01310100', endereco: 'Avenida Paulista', numero: '1000', complemento: null, bairro: 'Bela Vista', cidade: 'São Paulo', uf: 'SP' };
it('o que se disse na compra entra no papel sem digitar de novo', () => {
  const v = daCompra(n, true);
  expect(leEndereco(v.lugar)).toMatchObject({ rua: 'Avenida Paulista', numero: '1000', bairro: 'Bela Vista', cidade: 'São Paulo', uf: 'SP' });
  expect(v.empresa).toBe('529.982.247-25');
  expect(daCompra({ ...n, documento: '11222333000181' }, false).empresa).toBe('11.222.333/0001-81');
});
it('o CPF de quem comprou não vira o documento de uma clínica com equipe', () => {
  expect(daCompra(n, false).empresa).toBe('');
});
