/** Como a Silvea entra neste aparelho. `toque`: o navegador oferece, e basta um botão. Os outros pedem o caminho escrito. */
export type Jeito = 'toque' | 'iphone' | 'android' | 'mac' | null;

export function jeitoDe(a: { ua: string; dedos: number; oferece: boolean; instalado: boolean }): Jeito {
  if (a.instalado) return null;
  if (a.oferece) return 'toque';
  // O iPad diz que é um Mac: só os dedos na tela contam a verdade.
  if (/iPhone|iPad|iPod/.test(a.ua) || (/Macintosh/.test(a.ua) && a.dedos > 1)) return 'iphone';
  if (/Android/.test(a.ua)) return 'android';
  if (/Macintosh/.test(a.ua) && /Version\/\d+.*Safari/.test(a.ua) && !/Chrome|Firefox|Edg/.test(a.ua)) return 'mac';
  return null;
}
/** Aberta pelo ícone no iPhone ou no iPad. Lá não há barra nem voltar: arquivo aberto na janela prende a pessoa, e imprimir não responde. */
export const noAppDoIphone = (): boolean => (navigator as { standalone?: boolean }).standalone === true;
export const instalado = (): boolean => noAppDoIphone() || matchMedia('(display-mode: standalone)').matches;

/** A página que o servidor entrega agora ainda aponta para a peça que abriu esta tela? Na dúvida, sim. */
export const mesmaVersao = (pagina: string, peca: string): boolean => !pagina.includes('/pecas/') || pagina.includes(peca);
