import { depoisDe, espera as sorteia, pausa } from './espera';
import { prova } from './prova.svelte';
import { conta } from './tropeco';

const BASE = '/api/v1';

/** Todo erro da API chega assim. `mensagem` já é o texto para a pessoa. */
export class ErroApi extends Error {
  readonly codigo: string;
  readonly status: number;
  /** Quanto o servidor pediu para esperar, em segundos. */
  readonly segundos: number;
  /** O corpo inteiro, para o erro que traz algo além do recado. */
  readonly corpo: unknown;
  constructor(status: number, codigo: string, mensagem: string, segundos = 0, corpo?: unknown) {
    super(mensagem);
    this.name = 'ErroApi';
    this.status = status;
    this.codigo = codigo;
    this.segundos = segundos;
    this.corpo = corpo;
  }
}

export const semConexao = (e: unknown): boolean => e instanceof ErroApi && e.codigo === 'sem_conexao';
export const ehErro = (e: unknown, ...codigos: string[]): boolean => e instanceof ErroApi && codigos.includes(e.codigo);
export function recado(e: unknown): string {
  if (e instanceof ErroApi) return e.message;
  // Tropeço nosso, não do servidor: a pessoa lê o recado e o motivo fica no console para quem for consertar.
  console.error(e);
  conta(e);
  return 'Algo falhou aqui. Tente de novo.';
}

type Metodo = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';
export interface Opcoes {
  sinal?: AbortSignal;
  /** Quantas vezes tentar quando o servidor está cheio ou, se `repete`, quando a rede cai. */
  tentativas?: number;
  /** O pedido pode ir de novo sem duplicar: leva `id` nosso ou `versao`. */
  repete?: boolean;
  /** Continua mesmo que a aba feche. */
  segura?: boolean;
  /** 401 aqui não é sessão vencida. */
  publica?: boolean;
  /** Cabeçalhos a mais. O celular do paciente manda o segredo do endereço por aqui. */
  cabecalhos?: Record<string, string>;
  /** Etiqueta da última resposta. Se nada mudou, o servidor diz 304 e aqui volta `undefined`. */
  etiqueta?: { v: string };
  /** O porquê que a tela já sabe, quando o servidor pedir PIN e motivo. A pessoa lê e pode trocar. */
  porque?: string;
}

let aoPerderSessao: () => void = () => {};
export function quandoPerderSessao(f: () => void): void {
  aoPerderSessao = f;
}

let aoPedirSenha: () => void = () => {};
/** 403 `troque_a_senha`: a senha ainda é a que outra pessoa deu. */
export function quandoPedirSenha(f: () => void): void {
  aoPedirSenha = f;
}

let aoFazer: ((passo: string) => void) | null = null;
/** Toda escrita diz no cabeçalho qual passo ela criou. Quem cuida do desfazer escuta aqui. */
export function quandoFizer(f: ((passo: string) => void) | null): void {
  aoFazer = f;
}

let aoChegar: () => void = () => {};
/** O servidor respondeu: se o fio ao vivo ainda espera a vez de tentar de novo, já pode. */
export function quandoChegar(f: () => void): void {
  aoChegar = f;
}

let aoErrar: ((codigo: string) => void) | null = null;
/** Passou um erro nosso, com código. O pedido de ajuda guarda, para a pessoa não ter de copiar. */
export function quandoErrar(f: ((codigo: string) => void) | null): void {
  aoErrar = f;
}

/** Em falha nossa, o recado leva o código do pedido: a pessoa lê para o suporte, e o painel acha na hora. */
function comCodigo(r: Response, m: string): string {
  const id = r.status === 500 ? (r.headers.get('x-request-id') ?? '') : '';
  if (!/^[0-9a-f]{8}/.test(id)) return m;
  const codigo = `${id.slice(0, 4)}-${id.slice(4, 8)}`.toUpperCase();
  aoErrar?.(codigo);
  return `${m} Código ${codigo}.`;
}

async function leErro(r: Response, grava: boolean): Promise<ErroApi> {
  const seg = Number(r.headers.get('retry-after')) || 0;
  try {
    const j = (await r.json()) as { erro?: { codigo?: string; mensagem?: string } };
    if (j.erro?.codigo) return new ErroApi(r.status, j.erro.codigo, comCodigo(r, j.erro.mensagem ?? 'Algo falhou aqui.'), seg, j);
  } catch {
    /* corpo que não é nosso: um servidor no meio do caminho respondeu */
  }
  const cheio = r.status === 502 || r.status === 503 || r.status === 504;
  // Quem respondeu foi o caminho, e não a Silvea: o servidor pode ter gravado antes de sair do ar. Repetir às cegas gravaria duas vezes.
  if (cheio && grava) return new ErroApi(0, 'sem_conexao', SEM_RESPOSTA);
  return cheio
    ? new ErroApi(503, 'cheio', 'Muita gente ao mesmo tempo. Tente de novo em instantes.', seg || 1)
    : new ErroApi(r.status, 'interno', comCodigo(r, 'Algo falhou aqui. Tente de novo.'), seg);
}

const CAIU = 'Sem conexão com o servidor. Confira a internet.';
const SEM_RESPOSTA = 'A resposta não chegou. A internet pode estar lenta: confira se já valeu antes de tentar de novo.';
/** Internet que parou sem cair deixa o pedido no ar por minutos, com o botão girando. O servidor começa a responder, ou desiste, antes disto. */
const PRAZO = { le: 20_000, grava: 60_000, chega: 60_000 };

async function uma<T>(metodo: Metodo, caminho: string, corpo: unknown, o: Opcoes): Promise<T> {
  const h: Record<string, string> = { accept: 'application/json', ...o.cabecalhos };
  if (metodo !== 'GET') h['x-silvea'] = '1';
  if (corpo !== undefined) h['content-type'] = 'application/json';
  if (o.etiqueta?.v) h['if-none-match'] = o.etiqueta.v;
  const corta = new AbortController();
  const desiste = (): void => corta.abort();
  const init: RequestInit = { method: metodo, headers: h, credentials: 'same-origin', signal: corta.signal };
  if (corpo !== undefined) init.body = JSON.stringify(corpo);
  if (o.segura) init.keepalive = true;
  if (o.sinal?.aborted) desiste();
  o.sinal?.addEventListener('abort', desiste);
  let tarde = false;
  let prazo: ReturnType<typeof setTimeout>;
  const espera = (ms: number): void => {
    clearTimeout(prazo);
    prazo = setTimeout(() => ((tarde = true), desiste()), ms);
  };
  espera(metodo === 'GET' ? PRAZO.le : PRAZO.grava);
  let chegou = false;
  try {
    const r = await fetch(BASE + caminho, init);
    chegou = true;
    // Resposta grande em internet lenta está andando: tem tempo próprio.
    espera(PRAZO.chega);
    if (r.ok || r.status === 304) aoChegar();
    if (o.etiqueta && r.status === 304) return undefined as T;
    if (!r.ok) throw await leErro(r, metodo !== 'GET');
    const passo = metodo === 'GET' ? null : r.headers.get('x-passo');
    if (passo) aoFazer?.(passo);
    const v = (r.status === 204 || r.headers.get('content-length') === '0' ? undefined : await r.json()) as T;
    // Só guarda a etiqueta do que chegou inteiro: senão o próximo pedido diria que já tem o que não tem.
    if (o.etiqueta) o.etiqueta.v = r.headers.get('etag') ?? '';
    return v;
  } catch (e) {
    if (e instanceof ErroApi || o.sinal?.aborted) throw e;
    // O servidor pode ter gravado, e só a resposta se perdeu.
    throw new ErroApi(0, 'sem_conexao', metodo !== 'GET' && (tarde || chegou) ? SEM_RESPOSTA : CAIU);
  } finally {
    clearTimeout(prazo!);
    o.sinal?.removeEventListener('abort', desiste);
  }
}

/** Arquivo não passa por `pede`, e também tem volta. */
export const anotaPasso = (passo: string | null): void => void (passo && aoFazer?.(passo));

/** O que está gravando agora. */
const GRAVANDO = new Set<Promise<unknown>>();
/** Espera as gravações em curso, dando certo ou não, por no máximo `teto`. */
export const terminaDeGravar = (teto = 2000): Promise<unknown> => (GRAVANDO.size ? Promise.race([Promise.allSettled([...GRAVANDO]), pausa(teto)]) : Promise.resolve());

export function pede<T>(metodo: Metodo, caminho: string, corpo?: unknown, o: Opcoes = {}): Promise<T> {
  const p = tenta<T>(metodo, caminho, corpo, o);
  if (metodo !== 'GET') {
    GRAVANDO.add(p);
    const tira = (): void => void GRAVANDO.delete(p);
    p.then(tira, tira);
  }
  return p;
}
async function tenta<T>(metodo: Metodo, caminho: string, corpo: unknown, o: Opcoes): Promise<T> {
  const vezes = o.tentativas ?? 3;
  let provei = false;
  for (let i = 0; ; i++) {
    try {
      return await uma<T>(metodo, caminho, corpo, o);
    } catch (e) {
      if (!(e instanceof ErroApi)) throw e;
      if (e.status === 401 && !o.publica) aoPerderSessao();
      if (e.codigo === 'troque_a_senha') aoPedirSenha();
      if (e.codigo === 'prove_que_e_voce' && !provei) {
        if (!(provei = await prova.aguarda(metodo === 'GET')) || o.sinal?.aborted) throw e;
        continue;
      }
      if (e.codigo === 'pede_pin') return prova.comPin(e, (x) => pede<T>(metodo, caminho, { ...(corpo as object), ...x }, o), o.porque);
      const cheio = e.status === 503;
      const caiu = e.codigo === 'sem_conexao' && (metodo === 'GET' || o.repete);
      if (i + 1 >= vezes || !(cheio || caiu)) throw e;
      await pausa(cheio ? depoisDe(e.segundos) : sorteia(i, 400));
      if (o.sinal?.aborted) throw e;
    }
  }
}

export const le = <T>(caminho: string, o?: Opcoes): Promise<T> => pede<T>('GET', caminho, undefined, o);

/** Monta `?a=1&b=2` sem os vazios. */
export function busca(p: Record<string, string | number | null | undefined>): string {
  const q = new URLSearchParams();
  for (const [k, v] of Object.entries(p)) if (v !== null && v !== undefined && v !== '') q.set(k, String(v));
  const s = q.toString();
  return s ? `?${s}` : '';
}
