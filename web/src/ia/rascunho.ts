/** Do que a IA sugeriu para a folha, sem perder uma palavra de quem escreveu. */
import { juntaParte, PARTES, partesDe } from '../atendimento/evolucao';
import type { Alerta, Rascunho } from './tipos';

/** O texto sem os títulos, que é o que se manda organizar. */
export function semTitulos(t: string): string {
  let r = '';
  let i = 0;
  for (const p of partesDe(t)) {
    r += t.slice(i, p.ini);
    i = p.fimTitulo;
  }
  return (r + t.slice(i)).trim();
}

const cita = (l: string[]): string => l.map((x) => `“${x}”`).join(', ').replace(/, ([^,]*)$/, ' e $1');
/** Um recado por tipo: cinco palavras estranhas são um problema só. */
export function dizAlertas(l: Alerta[]): string[] {
  const de = (t: 'numero' | 'palavra'): string[] => l.flatMap((a) => (a.tipo === t ? [a.o_que] : []));
  const [n, p] = [de('numero'), de('palavra')];
  return [
    ...(l.some((a) => a.tipo === 'sem_fonte') ? ['Não sei de onde isto veio'] : []),
    ...(l.some((a) => a.tipo === 'negacao') ? ['Um lado nega e o outro afirma'] : []),
    ...(n.length ? [`Ninguém disse o número ${n.join(' nem ')}`] : []),
    ...(p.length ? [`Ninguém disse ${p.length > 4 ? `${cita(p.slice(0, 3))} e mais ${p.length - 3}` : cita(p)}`] : []),
  ];
}

/** Só entra marcado o que passou limpo. */
export const deInicio = (r: Rascunho): boolean[] => r.itens.map((i) => !i.alertas.length);

const PEDACO = /^[ \t]*[-•*]?[ \t]*$/;

/**
 * Põe os itens escolhidos nas partes. A frase de origem sai do texto solto só se todas as linhas que ela sustenta
 * entraram: o que não foi usado, ou foi recusado, continua onde estava.
 */
export function aplica(texto: string, r: Rascunho, vale: boolean[], textos: string[]): string {
  const usadas = new Set<number>();
  r.itens.forEach((x, i) => vale[i] && x.fontes.forEach((n) => usadas.add(n)));
  r.itens.forEach((x, i) => !vale[i] && x.fontes.forEach((n) => usadas.delete(n)));
  let t = texto;
  let de = 0;
  r.frases.forEach((f, n) => {
    // Frase ouvida não está na folha.
    if (f.de !== null) return;
    const i = t.indexOf(f.texto, de);
    if (i < 0) return;
    if (!usadas.has(n)) return void (de = i + f.texto.length);
    const linha = t.lastIndexOf('\n', i - 1) + 1;
    const fimDaFrase = i + f.texto.length;
    const fimDaLinha = t.indexOf('\n', fimDaFrase) < 0 ? t.length : t.indexOf('\n', fimDaFrase);
    const antes = t.slice(linha, i);
    const depois = t.slice(fimDaFrase, fimDaLinha).replace(/^;?[ \t]*/, '');
    // Linha que ficou vazia some inteira.
    const some = PEDACO.test(antes) && !depois;
    t = some ? t.slice(0, linha) + t.slice(Math.min(t.length, fimDaLinha + 1)) : t.slice(0, i) + depois + t.slice(fimDaLinha);
    de = some ? linha : i;
  });
  const novos = r.itens.flatMap((x, i) => (vale[i] && (textos[i] ?? x.texto).trim() ? [{ parte: x.parte, t: (textos[i] ?? x.texto).trim() }] : []));
  // Texto livre continua livre: um parágrafo por assunto, sem título.
  if (!partesDe(t).length) return [t.trim(), ...PARTES.map((p) => novos.filter((n) => n.parte === p.k).map((n) => n.t).join('\n'))].filter(Boolean).join('\n\n');
  for (const n of novos) t = juntaParte(t, n.parte, n.t);
  return t;
}

export const relogio = (ms: number): string => `${Math.floor(ms / 60_000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`;
