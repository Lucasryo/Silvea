/** O banco guarda as chaves em outra ordem: comparar o texto do JSON diria que tudo mudou. */
const reto = (v: unknown): string =>
  JSON.stringify(v, (_, x: unknown) => (x && typeof x === 'object' && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([a], [b]) => (a < b ? -1 : 1))) : x));
export const igual = (a: unknown, b: unknown): boolean => reto(a) === reto(b);
