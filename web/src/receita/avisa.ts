/** O aviso fala da posição na lista que subiu, não na de agora: aqui ele ganha a chave do item. O `geral` é da pessoa, sem item, e a chave fica vazia. */
export const ligaAvisos = <A extends { item: number; geral?: boolean }>(l: A[], chaves: string[]): (A & { chave: string })[] =>
  l.flatMap((a) => (a.geral ? [{ ...a, chave: '' }] : chaves[a.item] ? [{ ...a, chave: chaves[a.item]! }] : []));
/** Saiu o item, sai o aviso dele. O que é da pessoa fica até o servidor dizer outra coisa. */
export const aindaValem = <A extends { chave: string; geral?: boolean }>(l: A[], chaves: string[]): A[] => l.filter((a) => a.geral || chaves.includes(a.chave));

/** O nome do aviso, pelo que ele é. Serve à linha do remédio e à janela de assinar. */
export function tituloDe(a: { id: string; tipo?: string; geral?: boolean | undefined }, nome = ''): string {
  const q = a.id.split(':')[0];
  if (q === 'nao_conheco') return 'Não conheço esta alergia: confira você';
  if (q === 'nao_comparo') return 'Não conheço este remédio: confira você';
  if (q === 'dose') return 'É isso mesmo?';
  if (q === 'nome') return 'Confira o nome';
  if (q === 'dentro') return 'Tem outro remédio no texto?';
  if (a.geral) return 'Falta registrar uma alergia';
  return nome || ({ alergia: 'Alergia registrada', especie: 'Cuidado com a espécie', repetido: 'Já em uso' }[a.tipo ?? ''] ?? 'Confira');
}
/** O que a pessoa diz ao marcar que viu. */
export const cienciaDe = (a: { id: string; geral?: boolean | undefined }): string => (a.id.startsWith('dentro:') ? 'Conferi: fica no texto' : /^(?:nao_|nome:)/.test(a.id) ? 'Já conferi' : a.id.startsWith('dose:') ? 'É isso mesmo' : a.geral ? 'Vi e quero assinar assim' : 'Vi e quero manter');
