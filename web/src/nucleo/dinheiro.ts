import { semAcento } from './texto';
import type { Centavos } from './tipos';
const INTEIRO = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'BRL', maximumFractionDigits: 0 });
const CHEIO = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'BRL' });
/** Sem os zeros quando não há centavos. */
export const reais = (v: Centavos): string => (v % 100 ? CHEIO : INTEIRO).format(v / 100);

/** O teto do servidor, R$ 100 milhões. Acima disto é erro de digitação. */
export const TETO: Centavos = 10_000_000_000;
/** Lê o que a pessoa digitou: `1.234,5`, `R$ 80`, `80.50`. Sem sentido, `null`: a tela nunca adivinha valor. */
export function leReais(texto: string): Centavos | null {
  const t = texto.replace(/R\$|\s/g, '');
  const m = /^(\d{1,3}(?:\.\d{3})+|\d+)(?:,(\d{0,2}))?$/.exec(t) ?? /^(\d+)\.(\d{1,2})$/.exec(t);
  if (!m) return null;
  const v = Number(m[1]!.replaceAll('.', '')) * 100 + Number((m[2] ?? '').padEnd(2, '0'));
  return v <= TETO ? v : null;
}
/**
 * O que se escreve na busca de uma lista com valores. `R$ 1,00` e `1,00` são só um real; sem os centavos, qualquer pedaço
 * serve, como num nome. As palavras valem em qualquer ordem.
 */
export function procura(busca: string): (texto: string, valor: Centavos) => boolean {
  const valores: Centavos[] = [];
  const resto = semAcento(busca).replace(/(?:r\$\s*)?(\d[\d.]*,\d{2})(?!\d)/g, (tudo, n: string) => {
    const v = leReais(n);
    if (v === null) return tudo;
    valores.push(v);
    return ' ';
  });
  const palavras = resto.replaceAll('r$', ' ').split(/\s+/).filter(Boolean);
  return (texto, valor) => {
    if (valores.some((v) => v !== valor)) return false;
    const t = `${semAcento(texto)} ${noCampo(valor)} ${(valor / 100).toFixed(2).replace('.', ',')}`;
    return palavras.every((x) => t.includes(x));
  };
}
/** Como o valor aparece dentro do campo: `1.234,50`, ou `80` quando não há centavos. */
export const noCampo = (v: Centavos | null): string => (v === null ? '' : reais(v).replace(/[^\d.,-]/g, ''));
/** `+ R$ 60` ou `- R$ 60`, com o sinal de menos de verdade. */
export const comSinal = (v: Centavos): string => (v === 0 ? reais(0) : `${v > 0 ? '+' : '\u2212'} ${reais(Math.abs(v))}`);

const PARTE = new Intl.NumberFormat('pt-BR', { maximumFractionDigits: 2 });
/** Porcentagem vem em centésimos: 4050 é `40,5%`. */
export const cento = (centesimos: number): string => `${PARTE.format(centesimos / 100)}%`;
/** Sem casas, para número grande na tela. */
export const centoCheio = (centesimos: number): string => `${Math.round(centesimos / 100)}%`;
export function leCento(texto: string): number | null {
  const m = /^(\d{1,3})(?:[.,](\d{1,2}))?%?$/.exec(texto.replace(/\s/g, ''));
  const v = m ? Number(m[1]) * 100 + Number((m[2] ?? '').padEnd(2, '0')) : -1;
  return v >= 0 && v <= 10_000 ? v : null;
}
/** As mesmas contas do servidor, só para a prévia. Quem grava é sempre ele. */
export const parteDe = (valor: Centavos, centesimos: number): Centavos => Math.floor((valor * centesimos + 5000) / 10_000);
export function divide(total: Centavos, parcelas: number): Centavos[] {
  const n = Math.max(1, parcelas);
  return Array.from({ length: n }, (_, i) => Math.floor(total / n) + (i < total % n ? 1 : 0));
}
