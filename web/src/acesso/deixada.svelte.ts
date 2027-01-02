import { naAba } from '../nucleo/caixa';
import { untrack } from 'svelte';
import { avisos } from '../nucleo/avisos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { primeiro } from '../nucleo/texto';
import type { Cargo } from '../nucleo/tipos';

/** O que já estava escrito de uma pessoa nova quando o plano encheu. Mora só nesta aba, e nunca com a senha. */
export interface Deixada { nome: string; email: string; cargo: Cargo; registro?: string; /** A própria pessoa põe o registro ao entrar. */ depois?: boolean; volta: string }
const ONDE = 'silvea.pessoa';
export function leDeixada(): Deixada | null {
  try {
    const d = JSON.parse(naAba.le(ONDE) ?? 'null') as Deixada | null;
    return d && typeof d.nome === 'string' && typeof d.email === 'string' && typeof d.volta === 'string' && d.volta.startsWith('/') ? d : null;
  } catch {
    return null;
  }
}
export const larga = (): void => naAba.tira(ONDE);
let voltando = false;
/** O plano já comporta a pessoa: volta ao cadastro dela, com o que estava escrito. Sem nada deixado, fica onde está. */
export function voltaAoCadastro(): void {
  const d = leDeixada();
  if (!d) return;
  voltando = true;
  rota.vai(`${d.volta}?nova=1`);
}
/** Vai resolver o plano. Ao sair de lá, a tela oferece voltar ao cadastro que ficou no meio. */
export function deixa(d: Deixada, para: string): void {
  naAba.poe(ONDE, JSON.stringify(d));
  voltando = false;
  rota.vai(para);
  const la = rota.pedacos[0];
  const solta = $effect.root(() => {
    $effect(() => {
      if (rota.pedacos[0] === la) return;
      queueMicrotask(() => solta());
      untrack(() => !voltando && leDeixada() && avisos.mostra(`O cadastro de ${primeiro(d.nome)} está guardado.`, () => rota.vai(`${d.volta}?nova=1`), 'Continuar'));
    });
  });
}
