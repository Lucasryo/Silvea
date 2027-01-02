import type { Id, Instante } from '../nucleo/tipos';

export interface Cert { id: Id; titular: string; documento: string; emissor: string; serie: string; vale_de: Instante; vale_ate: Instante; posto_em: Instante; situacao: 'pronto' | 'vencido' | 'travado'; versao: number }
export interface Previa { titular: string; documento: string; emissor: string; vale_de: Instante; vale_ate: Instante; avisos: string[] }
export const AVISO: Record<string, string> = {
  nome_diferente: 'O nome no certificado está diferente do seu cadastro. Confira se é o seu.',
  cnpj_diferente: 'O CNPJ é diferente do que está no cadastro da clínica.',
  vence_logo: 'Ele vence em pouco tempo. Já dá para usar, mas peça o próximo.',
  servidor_de_teste: 'Este servidor aceita certificado de teste. A assinatura não vale fora daqui.',
};
/** Quanto da validade já passou, de 0 a 1, e quantos dias restam. */
export function validade(c: Pick<Cert, 'vale_de' | 'vale_ate'>, agora: number): { passou: number; dias: number } {
  const [a, b] = [Date.parse(c.vale_de), Date.parse(c.vale_ate)];
  return { passou: b > a ? Math.min(1, Math.max(0, (agora - a) / (b - a))) : 1, dias: Math.max(0, Math.ceil((b - agora) / 864e5)) };
}
export async function emBase64(a: Blob): Promise<string> {
  const b = new Uint8Array(await a.arrayBuffer());
  let s = '';
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
}
/** Os certificados A1 têm poucos KB. Arquivo grande é engano de quem escolheu. */
export function serveOArquivo(nome: string, bytes: number): string {
  if (!/\.(pfx|p12)$/i.test(nome)) return 'O certificado A1 é um arquivo que termina em .pfx ou .p12.';
  return bytes > 100_000 ? 'Grande demais para ser um certificado. Confira o arquivo.' : '';
}
/** O que muda no papel, dito por quem recusou assinar com o certificado. */
export const porQueAMao = (aviso: string | null | undefined): string =>
  aviso === 'certificado_vencido' ? 'O seu certificado venceu. O papel saiu com a linha para assinar à mão.' : aviso === 'certificado_travado' ? 'O PIN mudou e o certificado ficou trancado. O papel saiu com a linha para assinar à mão. Ponha o arquivo de novo em Minha conta.' : aviso === 'nuvem_no_papel' ? 'Você escolheu assinar no papel nesta entrada. Ele saiu com a linha para assinar à mão.' : '';
