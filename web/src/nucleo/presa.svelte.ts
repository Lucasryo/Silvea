import { ErroApi } from './api';
import { demora } from './tempo';

/**
 * PIN, senha ou código presos depois de cinco erros. Conta pelo relógio, e não de um em um: na aba de trás o navegador
 * atrasa o passo, e a espera pode ser de horas. Chame ao montar o componente.
 */
export interface Presa {
  /** Quantos segundos faltam. Zero é livre. */
  readonly falta: number;
  /** O mesmo, como gente diz. Só muda a cada minuto, para o leitor de tela não repetir a cada segundo. */
  readonly diz: string;
  /** Começa a contar se o servidor mandou esperar. Falso é outro erro, e quem chamou mostra o recado. */
  pega: (e: unknown) => boolean;
  solta: () => void;
}
export function presa(): Presa {
  let fim = $state(0);
  let falta = $state(0);
  $effect(() => {
    if (!fim) return;
    const t = setInterval(() => {
      falta = Math.max(0, Math.ceil((fim - Date.now()) / 1000));
      if (!falta) fim = 0;
    }, 1000);
    return () => clearInterval(t);
  });
  return {
    get falta() { return falta; },
    get diz() { return demora(falta); },
    pega(e) {
      if (!(e instanceof ErroApi) || e.codigo !== 'muitas_tentativas' || !e.segundos) return false;
      falta = Math.max(5, e.segundos);
      fim = Date.now() + falta * 1000;
      return true;
    },
    solta() {
      fim = falta = 0;
    },
  };
}
