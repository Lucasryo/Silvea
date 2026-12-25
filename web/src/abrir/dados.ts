import type { Jeito } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import { pede } from '../nucleo/api';

export interface AreaAberta { id: AreaId; nome: string; texto: string; conselhos: string[] }
export interface Comeco {
  porta: 'convite' | 'aberta' | 'fila' | 'fechada';
  visita: string; teste_dias: number | null; areas: AreaAberta[];
  area: AreaId | null; jeito: Jeito | null; enigma: { sal: string; bits: number } | null;
}
export interface Endereco { slug: string; livre: boolean; sugestao: string | null; motivo: string | null }
export interface Termos { versao: string; partes: { titulo: string; texto: string }[] }

/** O endereço das clínicas é o desta página, sem o `abrir`. */
export const enderecoDe = (slug: string): string => `${slug}.${location.host.replace(/^abrir\./, '')}`;
/** O bilhete vai depois do `#`, que o navegador não manda a servidor nenhum. */
export const entradaDe = (slug: string, passe: string | null): string => `${location.protocol}//${enderecoDe(slug)}/${passe ? `#chegada=${passe}` : ''}`;
export const manda = <T>(rota: string, corpo: unknown, repete = false): Promise<T> => pede<T>('POST', `/abertura/${rota}`, corpo, { publica: true, repete });

const PECA: Partial<Record<AreaId, string>> = { odonto: 'odontologia', fono: 'fonoaudiologia', terapia_ocupacional: 'terapia-ocupacional' };
const IMAGENS = import.meta.glob<string>('../vitrine/quadros/*.webp', { eager: true, query: '?url', import: 'default' });
export const imagemDe = (a: AreaId): string => IMAGENS[`../vitrine/quadros/${PECA[a] ?? a}.webp`]!;

/** Trabalho comum de quem atende só. É sugestão: a pessoa troca. */
export const jeitoDe = (a: AreaId | null): Jeito => (a === 'medica' || a === 'odonto' || a === 'veterinaria' ? 'equipe' : 'sozinho');
export const UFS = 'AC AL AM AP BA CE DF ES GO MA MG MS MT PA PB PE PI PR RJ RN RO RR RS SC SE SP TO'.split(' ');

/** Senha que serve, dito enquanto se escreve. As regras são as do servidor. */
export function faltaNaSenha(senha: string, email: string): string {
  const n = 10 - [...senha].length;
  if (n > 0) return `Mais ${n} ${n === 1 ? 'letra' : 'letras'}. Uma frase curta é fácil de lembrar.`;
  return senha.toLowerCase() === email.toLowerCase() || new Set(senha).size === 1 ? 'Fácil de adivinhar. Tente uma frase curta.' : '';
}
/** PIN que se adivinha no primeiro palpite. Serve, mas a tela avisa. */
export const pinFraco = (p: string): boolean => p.length >= 4 && (new Set(p).size === 1 || '0123456789'.includes(p) || '9876543210'.includes(p));
/** `11900000000` vira `(11) 90000-0000` enquanto se digita. */
export function telefoneBonito(t: string): string {
  const n = t.replace(/\D/g, '').slice(0, 11);
  if (n.length < 3) return n;
  const corte = n.length > 10 ? 7 : 6;
  return `(${n.slice(0, 2)}) ${n.slice(2, corte)}${n.length > corte ? `-${n.slice(corte)}` : ''}`;
}
