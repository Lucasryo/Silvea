/** O que vem antes do nome e quase nunca está no endereço. É a mesma lista de `sugere`, em `abertura.rs`. */
const SOBRA = new Set(['clinica', 'consultorio', 'espaco', 'instituto', 'dr', 'dra', 'de', 'da', 'do', 'e']);

/**
 * O endereço da clínica a partir do que a pessoa escreveu: o nome, o endereço inteiro ou o link colado.
 * Vazio quando não dá para saber, e e-mail é o engano mais comum.
 */
export function enderecoDe(texto: string, base: string): string {
  if (texto.includes('@')) return '';
  const casa = `.${base.replace(/:\d+$/, '')}`;
  const limpo = texto.trim().toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '')
    .replace(/^https?:\/\//, '').replace(/[/?#].*$/, '').replace(/:\d+$/, '');
  const so = limpo.endsWith(casa) ? limpo.slice(0, -casa.length) : limpo;
  let palavras = so.split(/[\s.]+/).map((p) => p.replace(/[^a-z0-9-]/g, '')).filter(Boolean);
  // Uma palavra só é o endereço como ele é. Com espaço é o nome, e o endereço nasce sem a sobra.
  const i = palavras.findIndex((p) => !SOBRA.has(p));
  if (palavras.length > 1 && i > 0) palavras = palavras.slice(i);
  return palavras.join('-').replace(/^-+|-+$/g, '').slice(0, 40);
}
