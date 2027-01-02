import type { Jeito } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import { pede } from '../nucleo/api';
import foco from '../vitrine/oficios/foco.json';

export interface AreaAberta { id: AreaId; nome: string; texto: string; conselhos: string[] }
/** `ate` nulo é sem limite. `preco` é por mês, em centavos, como está no painel; zero é plano sem preço. */
export interface PlanoAberto { id: string; nome: string; ate: number | null; preco: number }
/** O que o código dá e quanto cada plano fica com ele. Plano em que ele não serve não vem. */
export interface CupomAberto { codigo: string; por_cento: number | null; valor: number | null; meses: number; precos: Record<string, number> }
export interface Comeco {
  porta: 'convite' | 'aberta' | 'fila' | 'fechada';
  /** Zero é pagar antes de entrar. Nulo é cobrança combinada à parte: aí a página não fala em preço. */
  visita: string; teste_dias: number | null; areas: AreaAberta[];
  /** Com convite, `planos` traz só o dele. Sem, os do site, e `plano` é o que vale para quem não escolhe. */
  plano: string; planos: PlanoAberto[];
  /** A versão dos termos que vale agora: é ela que a pessoa aceita. */
  termos: string;
  /** O número que o painel guarda, para falar com uma pessoa. */ whatsapp?: string | null;
  area: AreaId | null; jeito: Jeito | null; enigma: { sal: string; bits: number } | null;
}
export interface Endereco { slug: string; livre: boolean; sugestao: string | null; motivo: string | null }
export interface Termos { versao: string; partes: { titulo: string; texto: string }[] }

/** O endereço das clínicas é o desta página, sem o `abrir`. */
export const enderecoDe = (slug: string): string => `${slug}.${location.host.replace(/^abrir\./, '')}`;
/** O bilhete vai depois do `#`, que o navegador não manda a servidor nenhum. */
export const entradaDe = (slug: string, passe: string | null): string => `${location.protocol}//${enderecoDe(slug)}/${passe ? `#chegada=${passe}` : ''}`;
export const manda = <T>(rota: string, corpo: unknown, repete = false): Promise<T> => pede<T>('POST', `/abertura/${rota}`, corpo, { publica: true, repete });

const FOTOS = import.meta.glob<string>(['../vitrine/oficios/*-{640,1280,cartao-160,cartao-240,cartao-352,cartao-480}.avif', '../vitrine/fotos/noite-{1000,2000}.avif'], { eager: true, query: '?url', import: 'default' });
/** A foto da profissão, a mesma do site. Sem profissão ainda, o fim do dia. */
export const fotoDe = (a: AreaId | null, grande = false): string => FOTOS[a ? `../vitrine/oficios/${a}-${grande ? 1280 : 640}.avif` : `../vitrine/fotos/noite-${grande ? 2000 : 1000}.avif`]!;
/** A mesma foto no tamanho do cartão de escolher: o aparelho pega a que serve à tela dele. A inteira só desce depois da escolha.
 * Na tela, `sizes` é escrito: com `auto`, a foto que não chega ocupa 300 px e alarga a página no celular. */
export const cartoesDe = (a: AreaId): string => [160, 240, 352, 480].map((l) => `${FOTOS[`../vitrine/oficios/${a}-cartao-${l}.avif`]} ${l}w`).join();
/** Onde está o assunto da foto, de cima para baixo: o corte deitado não pode perder o rosto. */
export const focoDe = (a: AreaId | null): string => `50% ${a ? foco[a] : 50}%`;
/** Quem vem do site já escolheu: `?area=veterinaria`. */
export const areaDoEndereco = (busca: string, abertas: AreaAberta[]): AreaId | null => abertas.find((a) => a.id === new URLSearchParams(busca).get('area'))?.id ?? null;
/** Quem tocou num plano do site chega com ele escolhido: `?plano=rede`. */
export const planoDoEndereco = (busca: string, planos: PlanoAberto[]): string | null => planos.find((p) => p.id === new URLSearchParams(busca).get('plano'))?.id ?? null;
/** O código do link que a Silvea manda, ou do anúncio no site: `?cupom=VERAO`. */
export const cupomDoEndereco = (busca: string): string => (new URLSearchParams(busca).get('cupom') ?? '').trim().slice(0, 24);
export const cabem = (p: PlanoAberto): string => (p.ate === null ? 'Pessoas sem limite' : p.ate === 1 ? 'Uma pessoa' : `Até ${p.ate} pessoas`);
/** O site mora no endereço sem o `abrir`. */
export const doSite = (): string => `${location.protocol}//${location.host.replace(/^abrir\./, '')}${import.meta.env.DEV ? '/vitrine/' : '/'}`;

/** Quando não há plano para dizer: trabalho comum de quem atende só. */
export const jeitoDe = (a: AreaId | null): Jeito => (a === 'medica' || a === 'odonto' || a === 'veterinaria' ? 'equipe' : 'sozinho');
export const UFS = 'AC AL AM AP BA CE DF ES GO MA MG MS MT PA PB PE PI PR RJ RN RO RR RS SC SE SP TO'.split(' ');

/** O mínimo, enquanto a regra inteira, a de `acesso/senha.ts` e do servidor, não desce. */
export function faltaNaSenha(senha: string, email: string, _nomes: string[] = []): string {
  const n = 10 - [...senha].length;
  if (n > 0) return `Mais ${n} ${n === 1 ? 'letra' : 'letras'}. Uma frase curta é fácil de lembrar.`;
  return senha.toLowerCase() === email.toLowerCase() || new Set(senha).size === 1 ? 'Fácil de adivinhar. Tente uma frase curta.' : '';
}
const CAIXAS = ['gmail.com', 'hotmail.com', 'outlook.com', 'icloud.com', 'yahoo.com', 'yahoo.com.br', 'uol.com.br', 'bol.com.br', 'terra.com.br', 'live.com'];
/** Endereços de verdade que só parecem outro. */
const EXISTEM = new Set([...CAIXAS, 'ymail.com', 'mail.com', 'gmx.com', 'aol.com', 'hotmail.com.br', 'outlook.com.br']);
/** Uma letra a mais, a menos, trocada ou fora de lugar. */
function quase(a: string, b: string): boolean {
  let i = 0, j = 0;
  while (i < a.length && a[i] === b[i]) i++;
  while (j < Math.min(a.length, b.length) - i && a.at(-1 - j) === b.at(-1 - j)) j++;
  const [x, y] = [a.slice(i, a.length - j), b.slice(i, b.length - j)];
  return Math.max(x.length, y.length) === 1 || (x.length === 2 && x === [...y].reverse().join(''));
}
/** O e-mail que a pessoa quis escrever, quando o endereço está a uma letra de um conhecido. É só pergunta: quem troca é ela. */
export function quisDizer(email: string): string {
  const [quem, casa = ''] = email.trim().toLowerCase().split('@');
  if (!quem || !casa || EXISTEM.has(casa)) return '';
  const certo = casa === 'gmail.com.br' ? 'gmail.com' : CAIXAS.find((x) => quase(casa, x));
  return certo ? `${email.trim().split('@')[0]}@${certo}` : '';
}
/** PIN que se adivinha no primeiro palpite. Serve, mas a tela avisa. */
export const pinFraco = (p: string): boolean => p.length >= 4 && (new Set(p).size === 1 || '0123456789'.includes(p) || '9876543210'.includes(p));
/** `11900000000` vira `(11) 90000-0000` enquanto se digita. */
export function telefoneBonito(t: string): string {
  let n = t.replace(/\D/g, '');
  // O teclado do celular às vezes preenche com o país.
  if (n.length > 11 && n.startsWith('55')) n = n.slice(2);
  n = n.slice(0, 11);
  if (n.length < 3) return n;
  const corte = n.length > 10 ? 7 : 6;
  return `(${n.slice(0, 2)}) ${n.slice(2, corte)}${n.length > corte ? `-${n.slice(corte)}` : ''}`;
}
