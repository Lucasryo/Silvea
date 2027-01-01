import type { AreaId } from '../areas/tipos';
import type { Respostas } from '../primeiro/respostas';
import { sha256 } from './conta';

/** O que se escreve na abertura. Senha nunca entra aqui. */
export interface Escrito extends Respostas { area: AreaId | null; plano: string | null; cupom: string; nome: string; slug: string; pessoa: string; atende: boolean; email: string; telefone: string }
export const nada = (): Escrito => ({ area: null, plano: null, cupom: '', nome: '', slug: '', pessoa: '', atende: true, email: '', telefone: '', com: null, recebe: null, vem: null });
interface NaAba { segredo?: string; busca?: string; f?: Partial<Escrito> }
export interface JaCriada { slug: string; nome: string }

const ABA = 'silvea.abrir', APARELHO = 'silvea.abrir.rascunho', CRIADA = 'silvea.abrir.criada';
const DIA = 86_400_000;
/** Até quando o aparelho lembra o que se escreveu, e a clínica que já nasceu nele. */
const RASCUNHO = 7 * DIA, NASCIDA = 30 * DIA;

/** De que convite é o rascunho, sem guardar o convite: o segredo dele não fica no aparelho. */
const marca = (segredo: string): string => (segredo ? [...sha256(segredo)].slice(0, 3).join('.') : '');
function abre<T>(onde: Storage | undefined, chave: string): T | null {
  try {
    return JSON.parse(onde?.getItem(chave) ?? 'null') as T | null;
  } catch {
    return null;
  }
}
/** Janela anônima e aparelho cheio não guardam. A abertura anda do mesmo jeito. */
function poe(onde: () => Storage, chave: string, v: unknown): void {
  try {
    if (v === null) onde().removeItem(chave);
    else onde().setItem(chave, JSON.stringify(v));
  } catch { /* segue sem guardar */ }
}
const loja = (qual: 'localStorage' | 'sessionStorage'): Storage | undefined => {
  try {
    return globalThis[qual];
  } catch {
    return undefined;
  }
};
const texto = (v: unknown): v is string => typeof v === 'string';

export const naAba = (): NaAba => abre<NaAba>(loja('sessionStorage'), ABA) ?? {};
export const guardaNaAba = (g: NaAba | null): void => poe(() => sessionStorage, ABA, g);

/** Fechou a aba e voltou outro dia: o que é da clínica continua escrito. O e-mail e o telefone ficam só na aba. */
export function doAparelho(segredo: string, agora = Date.now()): Partial<Escrito> | null {
  const g = abre<{ de: string; em: number; f: Partial<Escrito> }>(loja('localStorage'), APARELHO);
  if (!g || g.de !== marca(segredo) || !(agora - g.em < RASCUNHO) || !texto(g.f?.nome)) return null;
  return g.f;
}
export function guardaNoAparelho(segredo: string, f: Escrito, agora = Date.now()): void {
  const { email: _e, telefone: _t, ...resto } = f;
  poe(() => localStorage, APARELHO, resto.nome.trim() || resto.pessoa.trim() || resto.com ? { de: marca(segredo), em: agora, f: resto } : null);
}
export const esqueceRascunho = (): void => poe(() => localStorage, APARELHO, null);

/** A clínica que nasceu neste aparelho: quem parou no pagamento acha o caminho sem lembrar do endereço. */
export function jaCriada(agora = Date.now()): JaCriada | null {
  const g = abre<JaCriada & { em: number }>(loja('localStorage'), CRIADA);
  return g && texto(g.slug) && texto(g.nome) && agora - g.em < NASCIDA ? { slug: g.slug, nome: g.nome } : null;
}
export const lembraCriada = (c: JaCriada, agora = Date.now()): void => poe(() => localStorage, CRIADA, { ...c, em: agora });
export const esqueceCriada = (): void => poe(() => localStorage, CRIADA, null);
