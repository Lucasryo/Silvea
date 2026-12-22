/** Quem mexeu e quando, como fica guardado no navegador. */
export type Lembranca = `${string} ${number}`;
/** Só vale o que é da mesma pessoa: a presença de quem usou antes não segura a tela de quem entrou depois. */
export function lembra(guardado: string | null, eu: string | null): number | null {
  const [quem, quando] = (guardado ?? '').split(' ');
  const n = Number(quando);
  return eu && quem === eu && quando && Number.isFinite(n) ? n : null;
}
/** Zero minutos é sem trava. Relógio que andou para trás não conta como tempo parado. */
export const passou = (ultimo: number, agora: number, minutos: number): boolean => minutos > 0 && agora - ultimo >= minutos * 60_000;
