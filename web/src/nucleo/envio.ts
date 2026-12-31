import { anotaPasso, ErroApi } from './api';
import { noAppDoIphone } from './aparelho';
import { avisos } from './avisos.svelte';
import { noAndroid } from './noapp';

/** Arquivo que sobe e arquivo que desce. Fica fora de `api.ts` porque só algumas telas precisam. */
const BASE = '/api/v1';

function erro(status: number, corpo: string): ErroApi {
  try {
    const e = (JSON.parse(corpo) as { erro?: { codigo?: string; mensagem?: string } }).erro;
    if (e?.codigo) return new ErroApi(status, e.codigo, e.mensagem ?? 'Algo falhou aqui.');
  } catch {
    /* corpo que não é nosso */
  }
  if (status === 413) return new ErroApi(413, 'arquivo_grande', 'O arquivo é grande demais.');
  return new ErroApi(status, status ? 'interno' : 'sem_conexao', status ? 'Algo falhou aqui. Tente de novo.' : 'A conexão caiu no meio do envio. Tente de novo.');
}

/** Sem nada andar por este tempo, a internet parou sem cair: melhor dizer do que girar para sempre. Depois que tudo subiu, o servidor ainda confere o arquivo. */
export const PARADO = { subindo: 60_000, conferindo: 210_000 };

/** Manda o arquivo inteiro no corpo e conta quanto já foi, de 0 a 1. Com `id` na busca, repetir não duplica. */
export function envia<T>(caminho: string, arquivo: Blob, andou?: (parte: number) => void): Promise<T> {
  return new Promise<T>((ok, nao) => {
    const x = new XMLHttpRequest();
    let t: ReturnType<typeof setTimeout>;
    const espera = (ms: number): void => {
      clearTimeout(t);
      t = setTimeout(() => x.abort(), ms);
    };
    x.open('POST', BASE + caminho);
    x.setRequestHeader('x-silvea', '1');
    x.setRequestHeader('content-type', 'application/octet-stream');
    x.upload.onprogress = (e) => {
      espera(PARADO.subindo);
      if (e.lengthComputable) andou?.(e.loaded / e.total);
    };
    x.upload.onload = () => espera(PARADO.conferindo);
    x.onerror = x.onabort = () => nao(erro(0, ''));
    x.onloadend = () => clearTimeout(t);
    x.onload = () => {
      if (x.status >= 300) return nao(erro(x.status, x.responseText));
      try {
        const v = JSON.parse(x.responseText || 'null') as T;
        anotaPasso(x.getResponseHeader('x-passo'));
        ok(v);
      } catch {
        // A resposta veio cortada. Sem isto a tela ficaria enviando para sempre.
        nao(erro(0, ''));
      }
    };
    espera(PARADO.subindo);
    x.send(arquivo);
  });
}

/** O que houve com um trecho da conversa: chegou, foi recusado de vez, ou precisa ir de novo. */
type Sorte = 'foi' | 'recusado' | 'de_novo' | 'sem_sessao';
/** Internet que para sem cair não segura a fila inteira. */
const PRAZO_DO_TRECHO = 30_000;
/** Cheio, fora do ar, devagar ou acesso vencido: o som continua guardado e vai de novo. Só o recusado de vez fica de fora. */
export async function mandaTrecho(caminho: string, som: BodyInit): Promise<Sorte> {
  const corta = new AbortController();
  const t = setTimeout(() => corta.abort(), PRAZO_DO_TRECHO);
  try {
    const r = await fetch(BASE + caminho, { method: 'PUT', credentials: 'same-origin', headers: { 'x-silvea': '1', 'content-type': 'audio/wav' }, body: som, signal: corta.signal });
    if (r.ok) return 'foi';
    if (r.status === 401) return 'sem_sessao';
    return r.status >= 500 || r.status === 408 || r.status === 429 ? 'de_novo' : 'recusado';
  } catch {
    return 'de_novo';
  } finally {
    clearTimeout(t);
  }
}

/** Pega um arquivo do servidor. O nome vem do cabeçalho, quando há. Com `sinal`, quem não quer mais o arquivo para de baixar. */
export async function pega(caminho: string, corpo?: unknown, mais: Record<string, string> = {}, sinal: AbortSignal | null = null): Promise<{ blob: Blob; nome: string }> {
  let r: Response;
  try {
    r = await fetch(BASE + caminho, corpo === undefined ? { credentials: 'same-origin', headers: mais, signal: sinal } : { method: 'POST', credentials: 'same-origin', headers: { 'x-silvea': '1', 'content-type': 'application/json' }, body: JSON.stringify(corpo) });
  } catch {
    throw new ErroApi(0, 'sem_conexao', 'Sem conexão com o servidor. Confira a internet.');
  }
  if (!r.ok) throw erro(r.status, await r.text());
  const c = r.headers.get('content-disposition') ?? '';
  const nome = /filename\*=UTF-8''([^;]+)/i.exec(c)?.[1];
  let blob: Blob;
  try {
    blob = await r.blob();
  } catch {
    throw new ErroApi(0, 'sem_conexao', 'O arquivo chegou pela metade. Tente de novo.');
  }
  return { blob, nome: nome ? decodeURIComponent(nome) : (/filename="?([^";]+)/i.exec(c)?.[1] ?? '') };
}

/**
 * O endereço para mostrar dentro da tela. O tipo sai do conteúdo, não do que o servidor ou o arquivo dizem:
 * só PDF e imagem de verdade viram `blob:`, e nada que rode.
 */
export async function paraVer(blob: Blob): Promise<{ url: string; tipo: 'pdf' | 'imagem' } | null> {
  const b = new Uint8Array(await blob.slice(0, 12).arrayBuffer());
  const t = String.fromCharCode(...b);
  const tipo = t.startsWith('%PDF-') ? 'application/pdf' : t.startsWith('\xff\xd8\xff') ? 'image/jpeg' : t.startsWith('\x89PNG') ? 'image/png' : t.startsWith('RIFF') && t.slice(8) === 'WEBP' ? 'image/webp' : '';
  return tipo ? { url: URL.createObjectURL(new Blob([blob], { type: tipo })), tipo: tipo === 'application/pdf' ? 'pdf' : 'imagem' } : null;
}
/**
 * No aplicativo do iPhone quem recebe o arquivo é a folha do aparelho, que abre, imprime e guarda. Ela só abre logo
 * depois de um toque: se o arquivo demorou a chegar, o recado pede mais um.
 */
function naFolhaDoIphone(blob: Blob, nome: string): boolean {
  const files = [new File([blob], nome, { type: blob.type })];
  if (!noAppDoIphone() || !navigator.canShare?.({ files })) return false;
  const manda = (): void =>
    void navigator.share({ files }).catch((e: unknown) => {
      // Fechar a folha é desistir, não é erro.
      if (!(e instanceof DOMException && e.name === 'AbortError')) avisos.mostra('O arquivo está pronto.', manda, 'Abrir');
    });
  manda();
  return true;
}
export function guardaNoAparelho(blob: Blob, nome: string): void {
  if (noAndroid) return void import('./noapp-arquivo').then((m) => m.entrega(blob, nome));
  if (naFolhaDoIphone(blob, nome)) return;
  const u = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = u;
  a.download = nome;
  a.click();
  setTimeout(() => URL.revokeObjectURL(u), 4000);
}
export const tamanho = (n: number): string => (n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KB` : `${(n / 1024 / 1024).toFixed(1).replace('.', ',')} MB`);
