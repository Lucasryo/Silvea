import { cnpj, cnpjOuCpf, numaLinha } from '../cadastro/campos';
import { semAcento } from '../nucleo/texto';
import type { DadosDaNota } from '../ligacoes/assinatura';

/** O nome como sai no papel, com ou sem o título, é da mesma pessoa. */
export function mesmaPessoa(a: string, b: string): boolean {
  const so = (t: string): string => semAcento(t.trim()).replace(/^(?:dra?|doutora?|enf|enfermeir[ao]|profa?)\b\.?\s*/, '').replace(/\s+/g, ' ');
  return so(a) === so(b);
}
/** O endereço e o documento que a pessoa deu na compra, para o passo do papel já vir escrito. CPF só serve à clínica de uma pessoa. */
export function daCompra(n: DadosDaNota, sozinho: boolean): { lugar: string; empresa: string } {
  const lugar = numaLinha({ rua: n.endereco, numero: n.numero, complemento: n.complemento, bairro: n.bairro, cidade: n.cidade, uf: n.uf, cep: n.cep });
  const d = n.documento.replace(/[^0-9A-Z]/gi, '');
  return { lugar, empresa: d.length === 14 ? cnpj(d) : sozinho ? cnpjOuCpf(d) : '' };
}
