/** O que falta na senha nova, dito enquanto se escreve. Vazio é que serve. As regras são as do servidor. */
export function faltaNaSenha(nova: string, atual: string, email: string): string {
  const n = 10 - [...nova].length;
  if (n > 0) return `Mais ${n} ${n === 1 ? 'letra' : 'letras'}. Uma frase curta é fácil de lembrar.`;
  if (nova === atual) return 'É a mesma de agora.';
  if (nova.toLowerCase() === email.toLowerCase() || new Set(nova).size === 1) return 'Fácil de adivinhar. Tente uma frase curta.';
  return '';
}
