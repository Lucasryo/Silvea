/**
 * A Silvea dentro do aplicativo do Android. O aplicativo desenha o dia de quem atende e cuida do que o celular faz melhor:
 * digital, papel, arquivo e ditado. O resto é esta tela mesmo. No navegador nada disto existe, e `noAndroid` é falso.
 * As mensagens dos dois lados estão em `docs/ANDROID.md`.
 */
export interface Janela {
  postMessage(texto: string): void;
  onmessage: ((e: { data: string }) => void) | null;
}
export interface DoApp {
  t: string;
  [campo: string]: unknown;
}
const janela = (globalThis as { silveaApp?: Janela }).silveaApp;
export const noAndroid = janela !== undefined;

const ouvintes = new Map<string, Set<(m: DoApp) => void>>();
if (janela)
  janela.onmessage = (e) => {
    const m = JSON.parse(e.data) as DoApp;
    for (const f of ouvintes.get(m.t) ?? []) f(m);
  };

export const diz = (m: DoApp): void => janela?.postMessage(JSON.stringify(m));
export function ouve(t: string, f: (m: DoApp) => void): () => void {
  let s = ouvintes.get(t);
  if (!s) ouvintes.set(t, (s = new Set()));
  s.add(f);
  return () => s.delete(f);
}
