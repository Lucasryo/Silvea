/** O que vem antes do nome e quase nunca está no endereço. É a mesma lista de `sugere`, em `abertura.rs`. */
const SOBRA = new Set(['clinica', 'consultorio', 'espaco', 'instituto', 'dr', 'dra', 'de', 'da', 'do', 'e']);

/** Até onde a sugestão da abertura vai: a palavra inteira que passa disto fica de fora. O mesmo número de `sugere`. */
const LIMITE = 34;

/** O nome da clínica vira o endereço que a abertura sugeriu. Passo a passo como `sugere`: diferente, a pessoa não acha a clínica. */
function doNome(limpo: string): string {
  const palavras = limpo.split(/[^a-z0-9]+/).filter(Boolean);
  const i = palavras.findIndex((p) => !SOBRA.has(p));
  let s = '';
  for (const p of palavras.slice(Math.max(i, 0))) {
    if (s.length + p.length + 1 > LIMITE) break;
    s += (s && '-') + p;
  }
  return s;
}

/**
 * O endereço da clínica a partir do que a pessoa escreveu: o nome, o endereço inteiro ou o link colado.
 * Vazio quando não dá para saber, e e-mail é o engano mais comum.
 */
export function enderecoDe(texto: string, base: string): string {
  if (texto.includes('@')) return '';
  const limpo = texto.trim().toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
  // Com espaço, apóstrofo ou outro sinal é o nome. Sem nada disso é o endereço, e vale como ele é.
  if (!/^https?:\/\//.test(limpo) && /[^a-z0-9.:/?#=&%_-]/.test(limpo)) return doNome(limpo);
  const casa = `.${base.replace(/:\d+$/, '')}`;
  const host = limpo.replace(/^https?:\/\//, '').replace(/[/?#].*$/, '').replace(/:\d+$/, '');
  const so = host.endsWith(casa) ? host.slice(0, -casa.length) : host;
  return so.includes('.') ? doNome(so) : so.replace(/[^a-z0-9-]/g, '').replace(/^-+|-+$/g, '').slice(0, 40);
}

/** A profissão que a pessoa já escolheu: a da página em que está, ou a que veio no link de uma página para a outra. */
export const escolhida = (daPagina: string | undefined, busca: string): string | undefined => daPagina || /[?&]area=([a-z_]+)(?:&|$)/.exec(busca)?.[1];
