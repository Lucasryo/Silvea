import { palavras } from './senhas-comuns.json';

// A conta é a do servidor, em `nucleo/src/senha.rs`, com a mesma lista e os mesmos exemplos nos dois testes.
const SOBRA = 6;
const FILEIRAS = ['01234567890', 'abcdefghijklmnopqrstuvwxyz', 'qwertyuiop', 'asdfghjkl', 'zxcvbnm'];
const DISFARCE: Record<string, string> = { '0': 'o', '1': 'i', '!': 'i', '3': 'e', '4': 'a', '@': 'a', '5': 's', $: 's', '7': 't' };
const simples = (c: string): string => [...c.toLowerCase().normalize('NFD')][0] ?? c;
const letra = (c: string): boolean => /[\p{L}\p{N}]/u.test(c);

/** Quantas letras sobram sem as palavras fáceis, as sequências e as repetições. */
function sobra(senha: string, nomes: string[]): number {
  let t = [...senha.normalize('NFC')].map(simples).filter((c) => letra(c) || c in DISFARCE);
  // Só número é data, telefone ou documento.
  if (!t.some((c) => /\p{L}/u.test(c))) return 0;
  for (let p = 1; p <= t.length / 2; p++) {
    if (t.every((c, i) => i < p || c === t[i - p])) { t = t.slice(0, p); break; }
  }
  const cru = t.join('\u0001'), lido = t.map((c) => DISFARCE[c] ?? c).join('\u0001');
  const dos = nomes.flatMap((n) => [...n.normalize('NFC')].map(simples).join('').split(/[^\p{L}\p{N}]+/u)).filter((p) => [...p].length > 3);
  const fica = t.map(() => true);
  // O ano, que quase todo mundo põe no fim.
  t.forEach((_, i) => { if (/^(19|20)\d\d$/.test(t.slice(i, i + 4).join(''))) fica.fill(false, i, i + 4); });
  for (const p of [...palavras, ...dos].map((p) => [...p]).sort((a, b) => b.length - a.length)) {
    const junto = p.join('\u0001');
    for (let i = 0; i + p.length <= t.length; ) {
      const casa = fica.slice(i, i + p.length).every(Boolean) && (lido.startsWith(junto, i * 2) || cru.startsWith(junto, i * 2));
      if (casa) fica.fill(false, i, i + p.length);
      i += casa ? p.length : 1;
    }
  }
  // Dois passos iguais seguidos, parado, para a frente ou para trás, já são sequência.
  const passo = (i: number): string => {
    if (i < 1 || !fica[i] || !fica[i - 1]) return '';
    if (t[i] === t[i - 1]) return 'igual';
    for (const f of FILEIRAS) {
      const a = f.indexOf(t[i - 1]!), b = f.indexOf(t[i]!);
      if (a >= 0 && b >= 0 && Math.abs(b - a) === 1) return f[0]! + (b - a);
    }
    return '';
  };
  return t.filter((_, i) => fica[i] && !(passo(i) && passo(i) === passo(i - 1))).length;
}

/** O que falta na senha nova, dito enquanto se escreve. Vazio é que serve. `nomes` são o da pessoa e o da clínica. */
export function faltaNaSenha(nova: string, atual: string, email: string, nomes: string[] = []): string {
  const n = 10 - [...nova].length;
  if (n > 0) return `Mais ${n} ${n === 1 ? 'letra' : 'letras'}. Uma frase curta é fácil de lembrar.`;
  if (nova === atual) return 'É a mesma de agora.';
  if (sobra(nova, [email, ...nomes]) < SOBRA) return 'Fácil de adivinhar. Tente uma frase curta, sem o seu nome nem o da clínica.';
  return '';
}
