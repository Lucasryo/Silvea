/**
 * O que a tela lembra neste navegador. Cheio, ou bloqueado por quem cuida do computador, ele recusa até a leitura: aí o que
 * se guardou vale só até a página fechar, e nada para de abrir por isso.
 */
export interface Caixa {
  le: (k: string) => string | null;
  poe: (k: string, v: string) => void;
  tira: (k: string) => void;
  chaves: (comeco: string) => string[];
  /** Falso quando o que se guarda aqui some ao recarregar. */
  dura: () => boolean;
}
function caixa(loja: () => Storage): Caixa {
  const aqui = new Map<string, string>();
  const tenta = <T>(f: (s: Storage) => T, senao: T): T => {
    try {
      return f(loja());
    } catch {
      return senao;
    }
  };
  const poeLa = (k: string, v: string): boolean => tenta((s) => (s.setItem(k, v), true), false);
  const tira = (k: string): void => {
    aqui.delete(k);
    tenta((s) => s.removeItem(k), undefined);
  };
  return {
    le: (k) => aqui.get(k) ?? tenta((s) => s.getItem(k), null),
    poe: (k, v) => {
      const deu = poeLa(k, v);
      // O valor de antes, se ficasse, voltaria como se fosse o de agora.
      if (deu) return void aqui.delete(k);
      tira(k);
      aqui.set(k, v);
    },
    tira,
    chaves: (comeco) => [...aqui.keys(), ...tenta((s) => Object.keys(s), [])].filter((k) => k.startsWith(comeco)),
    dura: () => {
      const deu = poeLa('silvea.cabe', '1');
      tenta((s) => s.removeItem('silvea.cabe'), undefined);
      return deu;
    },
  };
}
export const naAba = caixa(() => sessionStorage);
export const noAparelho = caixa(() => localStorage);
