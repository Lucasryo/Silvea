const DDD = /^(1[1-9]|2[12478]|3[1-578]|4[1-9]|5[1345]|6[1-9]|7[134579]|8[1-9]|9[1-9])/;
const so = (t: string): string => t.replace(/\D/g, '');

/** Só os números que se guardam, ou nulo quando não dá para discar. É a leitura única, a mesma de `telefone_lido`, em
 *  `nucleo/src/registros.rs`: o 55 do país e o zero da operadora saem, e nenhum outro algarismo some. */
export function telefoneLido(t: string): string | null {
  const x = t.trim(), pais = x.startsWith('+');
  let n = so(x.replace(/[a-zà-ú].*$/i, ''));
  if (pais && !n.startsWith('55')) return n.length >= 8 && n.length <= 15 ? n : null;
  // 55 também é DDD: um número a mais num celular de lá não vira outro telefone.
  if (pais || (n.length >= 12 && /^55/.test(n) && !(n.length === 12 && /^559.[6-9]/.test(n)))) n = n.slice(2);
  n = n.replace(/^0/, '');
  return DDD.test(n) && (n.length === 11 ? n[2] === '9' : n.length === 10 && n[2]! >= '2') ? n : null;
}

/** O primeiro telefone e o que foi escrito depois dele: outro número, ou o recado de quem atende. */
export function separaFone(t: string): { um: string; resto: string } {
  for (const m of t.matchAll(/\s+(?=\S)|(?=[/,;|a-zà-ú])/gi)) {
    const um = t.slice(0, m.index), resto = t.slice(m.index).trimStart(), n = telefoneLido(um);
    // Com dez números e um espaço, o celular ainda pode estar no meio.
    if (n && (n.length > 10 || !/^\d/.test(resto) || so(resto).length >= 8)) return { um: um.trim(), resto };
  }
  return { um: t, resto: '' };
}

/** O número vira (11) 90000-0004 enquanto a pessoa digita. De outro país, começando com +, fica como foi escrito. O que
 *  sobra continua à vista: quem apaga é a pessoa. */
export function telefone(t: string): string {
  const { um, resto } = separaFone(t);
  if (resto) return `${telefone(um)} ${resto}`;
  let n = telefoneLido(t) ?? so(t);
  if (/^\s*\+/.test(t) && !(so(t).startsWith('55') && telefoneLido(t))) return `+${t.replace(/^\s*\+/, '').replace(/[^\d ()-]/g, '')}`;
  if (/^0[358]00/.test(n)) return n.replace(/^(\d{4})(\d{1,3})(\d*)$/, (_, a: string, b: string, c: string) => [a, b, c].filter(Boolean).join(' '));
  if (n.length > 3) n = n.replace(/^0/, '');
  if (n.length < 3 || n.startsWith('0')) return n;
  const meio = n.length > 10 ? 7 : 6;
  return `(${n.slice(0, 2)}) ${n.slice(2, meio)}${n.length > meio ? `-${n.slice(meio)}` : ''}`;
}
