/** Aceita também o CNPJ novo, com letras nas doze primeiras casas. */
const limpo = (t: string): string => t.toUpperCase().replace(/[^0-9A-Z]/g, '').slice(0, 14);

export const cnpjBonito = (t: string): string => {
  const c = limpo(t);
  return [c.slice(0, 2), c.slice(2, 5), c.slice(5, 8)].filter(Boolean).join('.') + (c.length > 8 ? `/${c.slice(8, 12)}` : '') + (c.length > 12 ? `-${c.slice(12)}` : '');
};

/** Confere os dois dígitos: cada letra vale o seu código menos 48. */
export function cnpjVale(t: string): boolean {
  const c = limpo(t);
  if (!/^[0-9A-Z]{12}\d{2}$/.test(c) || /^(.)\1+$/.test(c)) return false;
  const digito = (n: number): number => {
    let soma = 0;
    for (let i = 0; i < n; i++) soma += (c.charCodeAt(i) - 48) * (((n - 1 - i) % 8) + 2);
    const r = soma % 11;
    return r < 2 ? 0 : 11 - r;
  };
  return digito(12) === Number(c[12]) && digito(13) === Number(c[13]);
}
