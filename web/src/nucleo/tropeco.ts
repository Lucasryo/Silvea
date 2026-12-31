import { pecaEsperada } from './pecaVelha';

/**
 * Quando a tela quebra no navegador de alguém, a gente fica sabendo sem a pessoa precisar contar.
 * Vai só o nome do defeito e a linha do código. Texto de erro que pode trazer algo digitado não sai daqui.
 */
let endereco = '';
let onde: () => string = () => 'tela';
let quantos = 0;
const vistos = new Set<string>();
/** Estes nomes são do próprio navegador, sobre o código. Os outros podem citar dado, e deles vai só o nome. */
const DO_CODIGO = ['TypeError', 'RangeError', 'ReferenceError', 'SyntaxError'];
/** Uma tela quebrada em laço não vira enxurrada. */
const POR_PAGINA = 5;

export function textoDe(e: unknown): string {
  if (!(e instanceof Error)) return 'A tela quebrou sem dizer por quê';
  return DO_CODIGO.includes(e.name) ? `${e.name}: ${e.message}` : e.name;
}
/** Do rastro do navegador sai só arquivo, linha e coluna. */
export function pilhaDe(e: unknown): string {
  const l = e instanceof Error ? [...(e.stack ?? '').matchAll(/([\w.-]+\.(?:js|ts|svelte))(?:\?[^:\s)]*)?:(\d+):(\d+)/g)] : [];
  return l.slice(0, 12).map((m) => `${m[1]}:${m[2]}:${m[3]}`).join('\n');
}
export function conta(e: unknown): void {
  if (!endereco || quantos >= POR_PAGINA) return;
  // Pedido que falhou o servidor já anotou, e desistir de um pedido não é defeito.
  if (e instanceof Error && (e.name === 'ErroApi' || e.name === 'AbortError')) return;
  if (pecaEsperada(e, Date.now())) return;
  const [texto, pilha] = [textoDe(e), pilhaDe(e)];
  if (vistos.has(texto + pilha)) return;
  vistos.add(texto + pilha);
  quantos++;
  const corpo = JSON.stringify({ texto, onde: onde().toLowerCase().replace(/[^a-z_/-]/g, '').slice(0, 60), pilha });
  void fetch(endereco, { method: 'POST', keepalive: true, credentials: 'same-origin', headers: { 'content-type': 'application/json', 'x-silvea': '1' }, body: corpo }).catch(() => {});
}
export function ouveTropecos(para: string, lugar: () => string): void {
  [endereco, onde] = [para, lugar];
  addEventListener('error', (e) => {
    // Extensão do navegador e script de fora chegam sem erro dentro: não são nossos.
    if (e.error) conta(e.error);
  });
  addEventListener('unhandledrejection', (e) => conta(e.reason));
}
