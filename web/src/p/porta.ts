/** O segredo do endereço e a conversa com o servidor. Nada daqui vai para registro, nem sai desta aba. */
import { ErroApi, pede, type Opcoes } from '../nucleo/api';
import { pega as pega_ } from '../nucleo/envio';

const CHAVE = 'silvea.p.link';
const RASCUNHO = 'silvea.p.rascunho';
let segredo = '';
const cofre = {
  le: (k: string): string | null => {
    try {
      return sessionStorage.getItem(k);
    } catch {
      return null;
    }
  },
  poe: (k: string, v: string | null): void => {
    try {
      if (v === null) sessionStorage.removeItem(k);
      else sessionStorage.setItem(k, v);
    } catch {
      /* navegador sem espaço: a memória da página basta */
    }
  },
};

/** O que só a própria pessoa sabe dizer: o dia em que nasceu ou, no animal, o fim do telefone do tutor. */
export type Chave = { nascimento: string } | { telefone_final: string };

/** O que veio no código da televisão da sala. Troca a cada dez minutos e não abre nada sozinho. */
export interface Porta { tela: string; porta: string }
export function daSala(): Porta | null {
  const m = /^#aqui-([0-9a-f-]{36})-([0-9a-f]{16})$/.exec(location.hash);
  if (!m) return null;
  history.replaceState(null, '', location.pathname);
  return { tela: m[1]!, porta: m[2]! };
}
/** O segredo que a chegada pela sala devolveu passa a ser o deste endereço. */
export function usa(link: string): void {
  segredo = link;
  cofre.poe(RASCUNHO, null);
  cofre.poe(CHAVE, link);
}

/** Lê o segredo do `#`, tira da barra e guarda só nesta aba, para recarregar sem perder. */
export function pega(): boolean {
  const novo = location.hash.slice(1);
  const antes = cofre.le(CHAVE) ?? '';
  if (location.hash) history.replaceState(null, '', location.pathname);
  segredo = /^[0-9a-f]{64}$/.test(novo) ? novo : novo ? '' : antes;
  if (segredo !== antes) cofre.poe(RASCUNHO, null);
  cofre.poe(CHAVE, segredo || null);
  return segredo !== '';
}
export const rascunho = {
  le: <T>(): { v: T; versao: number } | null => {
    try {
      return JSON.parse(cofre.le(RASCUNHO) ?? 'null') as { v: T; versao: number } | null;
    } catch {
      return null;
    }
  },
  poe: (v: unknown, versao: number): void => cofre.poe(RASCUNHO, JSON.stringify({ v, versao })),
  tira: (): void => cofre.poe(RASCUNHO, null),
};

/** O arquivo de `/p/papel`, que o servidor só entrega com o segredo do link no cabeçalho. */
export const arquivo = (caminho: string): Promise<{ blob: Blob; nome: string }> => pega_(`/p${caminho}`, undefined, { 'x-link': segredo });

/** Para o pedido que sai quando a página fecha, e não pode esperar nada. */
export const cabecalho = (): Record<string, string> => ({ 'x-link': segredo });

/** Todo pedido daqui pode ir de novo: o servidor reconhece a repetição. */
export const chama = <T>(metodo: 'POST' | 'PUT', caminho: string, corpo: unknown = {}, o: Opcoes = {}): Promise<T> =>
  pede<T>(metodo, `/p${caminho}`, corpo, { publica: true, repete: true, ...o, cabecalhos: { 'x-link': segredo } });

export const passa = (e: unknown): boolean => e instanceof ErroApi && (e.status === 0 || e.status >= 500);
/** Não desiste por causa da internet: espera voltar e manda de novo. Quem toca uma vez não toca duas. */
export async function insiste<T>(f: () => Promise<T>, esperando: (sim: boolean) => void): Promise<T> {
  for (;;) {
    try {
      const r = await f();
      esperando(false);
      return r;
    } catch (e) {
      esperando(passa(e));
      if (!passa(e)) throw e;
      await new Promise<void>((ok) => {
        const fim = (): void => {
          clearTimeout(t);
          removeEventListener('online', fim);
          ok();
        };
        const t = setTimeout(fim, 5000 + Math.random() * 5000);
        addEventListener('online', fim);
      });
    }
  }
}
