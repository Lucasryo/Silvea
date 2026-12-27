/** O número vira (11) 90000-0004 enquanto a pessoa digita. Começando com +, é de outro país e fica como foi escrito. */
export function telefone(t: string): string {
  if (/^\s*\+/.test(t)) return `+${t.replace(/^\s*\+/, '').replace(/[^\d ()-]/g, '').slice(0, 20)}`;
  let n = t.replace(/\D/g, '');
  if (/^0[358]00/.test(n)) return n.slice(0, 11).replace(/^(\d{4})(\d{1,3})(\d*)$/, (_, a: string, b: string, c: string) => [a, b, c].filter(Boolean).join(' '));
  // O 55 do país e o zero da operadora não fazem parte do número.
  if (/^55\d{10,11}$/.test(n)) n = n.slice(2);
  else if (/^0\d{10,11}$/.test(n)) n = n.slice(1);
  n = n.slice(0, 11);
  if (n.length < 3) return n;
  const meio = n.length > 10 ? 7 : 6;
  return `(${n.slice(0, 2)}) ${n.slice(2, meio)}${n.length > meio ? `-${n.slice(meio)}` : ''}`;
}
