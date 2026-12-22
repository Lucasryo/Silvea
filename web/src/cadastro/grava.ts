import { ehErro, le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import type { FichaBase, Valores } from './campos';

/** Grava só o que mudou. Se outra pessoa mexeu em outro campo, junta; se mexeu no mesmo, avisa e devolve a nova. */
export async function grava<F extends FichaBase>(rota: string, antes: F, mudou: Valores): Promise<F> {
  try {
    return await pede<F>('PATCH', rota, { versao: antes.versao, ...mudou });
  } catch (e) {
    if (!ehErro(e, 'versao_antiga')) throw e;
    const nova = await le<F>(rota);
    if (Object.keys(mudou).some((k) => JSON.stringify(nova[k]) !== JSON.stringify(antes[k]))) throw e;
    return pede<F>('PATCH', rota, { versao: nova.versao, ...mudou });
  }
}
/** Grava e deixa o Desfazer no pé da tela, com os valores que estavam. */
export async function gravaComVolta<F extends FichaBase>(rota: string, antes: F, mudou: Valores, diz: string, troca: (f: F) => void): Promise<void> {
  const nova = await grava(rota, antes, mudou);
  troca(nova);
  const volta = Object.fromEntries(Object.keys(mudou).map((k) => [k, antes[k] ?? null]));
  avisos.mostra(diz, () => void grava(rota, nova, volta).then(troca, (e: unknown) => avisos.ruim(recado(e))));
}
