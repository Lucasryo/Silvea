import { le, pede } from '../nucleo/api';
import { formaDe } from './rio';

/** A taxa que a clínica combinou com a maquininha, em centésimos: 319 é 3,19%. Vale de `de` a `ate` vezes. */
export interface Combinada { forma: string; de: number; ate: number; taxa: number }

let lidas: Promise<Combinada[]> | null = null;
/** Sem rede, a janela segue sem sugestão: o servidor põe a combinada quando ninguém diz a taxa. */
export const combinadas = (): Promise<Combinada[]> =>
  (lidas ??= le<{ itens: Combinada[] }>('/caixa/taxas').then((r) => {
    // Alguém pode mudar em outra tela: vale por um minuto.
    setTimeout(() => (lidas = null), 60_000);
    return r.itens;
  }, () => ((lidas = null), [])));
export async function combina(forma: string, taxa: number): Promise<Combinada[]> {
  await pede('PUT', '/extrato/maquininha/combinado', { forma, de: 1, ate: 1, taxa });
  lidas = null;
  return combinadas();
}
export const daForma = (v: Combinada[], forma: string | null): Combinada[] => v.filter((c) => c.forma === forma).sort((a, b) => a.de - b.de);
/** A de uma vez só, que é a que vale quando ninguém diz em quantas foi. */
export const deUma = (v: Combinada[], forma: string | null): Combinada | undefined => daForma(v, forma).find((c) => c.de <= 1 && c.ate >= 1);
export const vezes = (c: Pick<Combinada, 'de' | 'ate'>): string => (c.ate <= 1 ? 'À vista' : c.de === c.ate ? `Em ${c.de} vezes` : `${c.de} a ${c.ate} vezes`);
export const ondeVale = (forma: string): string => (forma === 'credito' ? 'crédito à vista' : formaDe(forma).toLowerCase());
