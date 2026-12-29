/** O aviso fala da posição na lista que subiu, não na de agora: aqui ele ganha a chave do item. O `geral` é da pessoa, sem item, e a chave fica vazia. */
export const ligaAvisos = <A extends { item: number; geral?: boolean }>(l: A[], chaves: string[]): (A & { chave: string })[] =>
  l.flatMap((a) => (a.geral ? [{ ...a, chave: '' }] : chaves[a.item] ? [{ ...a, chave: chaves[a.item]! }] : []));
/** Saiu o item, sai o aviso dele. O que é da pessoa fica até o servidor dizer outra coisa. */
export const aindaValem = <A extends { chave: string; geral?: boolean }>(l: A[], chaves: string[]): A[] => l.filter((a) => a.geral || chaves.includes(a.chave));
