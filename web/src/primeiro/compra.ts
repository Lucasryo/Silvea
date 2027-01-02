import { cnpjOuCpf, numaLinha } from '../cadastro/campos';
import { semAcento } from '../nucleo/texto';
import type { DadosDaNota } from '../ligacoes/assinatura';

/** O nome como sai no papel, com ou sem o título, é da mesma pessoa. */
export function mesmaPessoa(a: string, b: string): boolean {
  const so = (t: string): string => semAcento(t.trim()).replace(/^(?:dra?|doutora?|enf|enfermeir[ao]|profa?)\b\.?\s*/, '').replace(/\s+/g, ' ');
  return so(a) === so(b);
}
/** O endereço e o documento que a pessoa deu na compra, para o passo do papel já vir escrito. */
export function daCompra(n: DadosDaNota): { lugar: string; empresa: string } {
  const lugar = numaLinha({ rua: n.endereco, numero: n.numero, complemento: n.complemento, bairro: n.bairro, cidade: n.cidade, uf: n.uf, cep: n.cep });
  return { lugar, empresa: cnpjOuCpf(n.documento) };
}
