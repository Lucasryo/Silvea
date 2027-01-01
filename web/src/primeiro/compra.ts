import { cnpj, cnpjOuCpf, numaLinha } from '../cadastro/campos';
import type { DadosDaNota } from '../ligacoes/assinatura';

/** O endereço e o documento que a pessoa deu na compra, para o passo do papel já vir escrito. CPF só serve à clínica de uma pessoa. */
export function daCompra(n: DadosDaNota, sozinho: boolean): { lugar: string; empresa: string } {
  const lugar = numaLinha({ rua: n.endereco, numero: n.numero, complemento: n.complemento, bairro: n.bairro, cidade: n.cidade, uf: n.uf, cep: n.cep });
  const d = n.documento.replace(/[^0-9A-Z]/gi, '');
  return { lugar, empresa: d.length === 14 ? cnpj(d) : sozinho ? cnpjOuCpf(d) : '' };
}
