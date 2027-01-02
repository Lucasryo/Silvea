import { cnpj } from '../cadastro/campos';
import type { PagoNoAno, Recebeu } from './tipos';

/** Quem recebeu, numa linha. Nada quando ninguém disse. */
export const recebidoPor = (v: Recebeu[] = []): string => {
  const c = v[0]?.cnpj;
  return c ? `Recebido no CNPJ ${cnpj(c)}` : v.length && v.every((r) => r.nome) ? `Recebido por ${v.map((r) => r.nome).join(' e ')}, no CPF` : '';
};
/** O ano em partes, uma para cada CNPJ e uma para cada pessoa que recebeu no CPF, como sai na folha. */
export const partesDoAno = (v: PagoNoAno[]): string[] => [...new Set(v.flatMap((i) => i.recebeu ?? []).map((r) => recebidoPor([r])).filter(Boolean))];
/** O servidor diz `CNPJ 11222333000181` ou os nomes: o número sai como se lê. */
export const emPalavras = (t: string): string => t.replace(/^CNPJ (\w{14})$/, (_, n: string) => `o CNPJ ${cnpj(n)}`);
