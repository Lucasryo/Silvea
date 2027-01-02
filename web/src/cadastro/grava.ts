import { ehErro, le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import type { FichaBase, Valores } from './campos';

/** O nome e a linha de baixo só mudam pelo papel, que o servidor recebe sempre inteiro: o que não for, fica vazio. */
const DO_PAPEL = ['nome', 'subtitulo', 'endereco', 'cnpj', 'cnes', 'telefone'];
export function pedidoDe(rota: string, base: FichaBase, mudou: Valores): { metodo: 'PATCH' | 'PUT'; corpo: Valores } {
  const papel = rota === '/clinica/dados' && Object.keys(mudou).some((k) => k === 'nome' || k === 'subtitulo');
  return papel
    ? { metodo: 'PUT', corpo: { ...Object.fromEntries(DO_PAPEL.map((k) => [k, base[k] ?? null])), ...mudou, versao: base.versao } }
    : { metodo: 'PATCH', corpo: { ...mudou, versao: base.versao } };
}
const manda = <F extends FichaBase>(rota: string, base: F, mudou: Valores, porque = ''): Promise<F> => {
  const { metodo, corpo } = pedidoDe(rota, base, mudou);
  return pede<F>(metodo, rota, corpo, { porque });
};

/** `porque` é o motivo que a tela já sabe, para a janela do PIN. Grava só o que mudou. Se outra pessoa mexeu em outro campo, junta; se mexeu no mesmo, avisa e devolve a nova. */
export async function grava<F extends FichaBase>(rota: string, antes: F, mudou: Valores, porque = ''): Promise<F> {
  try {
    return await manda(rota, antes, mudou, porque);
  } catch (e) {
    if (!ehErro(e, 'versao_antiga')) throw e;
    const nova = await le<F>(rota);
    if (Object.keys(mudou).some((k) => JSON.stringify(nova[k]) !== JSON.stringify(antes[k]))) throw e;
    return manda(rota, nova, mudou, porque);
  }
}
/** O que desfaz. O número de antes volta ao mesmo período, e o dia que ninguém tinha dito volta a ser sempre. */
export function comoEra(antes: FichaBase, mudou: Valores): Valores {
  const volta: Valores = Object.fromEntries(Object.keys(mudou).map((k) => [k, antes[k] ?? null]));
  if ('cnpj' in mudou && antes.ja_recebeu) volta.cnpj_desde = 'sempre';
  else if ('cnpj_desde' in mudou) volta.cnpj_desde ??= 'sempre';
  return volta;
}
/** Grava e deixa o Desfazer no pé da tela, com os valores que estavam. */
export async function gravaComVolta<F extends FichaBase>(rota: string, antes: F, mudou: Valores, diz: string, troca: (f: F) => void): Promise<void> {
  const nova = await grava(rota, antes, mudou);
  troca(nova);
  const volta = comoEra(antes, mudou);
  avisos.mostra(diz, () => void grava(rota, nova, volta).then(troca, (e: unknown) => avisos.ruim(recado(e))));
}
