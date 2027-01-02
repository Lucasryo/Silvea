import { plano, Riscada } from './frase';
import { quandoDito } from './quando';
import type { Dia } from '../nucleo/tipos';
import { DO_TEMPO, VAZIAS } from './vazias';

/** A frase sem o que a própria pessoa corrigiu. `confere` é que dava para ler de outro jeito; `solta`, que não se sabe o que ela trocou. */
export interface Emendada { t: string; confere?: true; solta?: string }
const AVISO = 'nao nao|ou melhor|melhor dizendo|quer dizer|digo(?! que)|alias|minto|corrigindo|desculpa|perdao|errei|me enganei|na verdade|opa|ops';
/** "Às 16h, não, às 17h", "às 16h, aliás 17h". O "não" sozinho só corrige entre vírgulas. */
const VOLTA = new RegExp(`(?<=\\S)(?:[,.;]? +(?:(?:nao, *)?(?:${AVISO})|nao(?= *,))\\b[ ,.]*(?:(?:nao|e|foi|seria|eu quis dizer|quis dizer|era)\\b[ ,]*)*)+(?=\\S)`);
/** "Às 16h não às 17h", ditado sem pausa, e "às 17h, não às 16h", que nega a segunda. */
const SECO = /(,?) +nao (?=(?:(?:para|pra) )?(?:as|pras|ao|no dia|dia|n[ao]|d[ao]|em|amanha|hoje|segunda|terca|quarta|quinta|sexta|sabado|\d))/;
const VERBO = /^(?:(?:marc|remarc|desmarc|agend|mud|pass|coloc|bot|deix|cobr|lanc)\w*|poe|ponha)(?: (?:para|pra))? +/;
const NUMERO = /(?:r\$ ?)?\d[\d.]*(?:(?:[:h/]|,)\d{1,2})*/;

type Parte = 'dia' | 'hora';
/** Onde está o último dia, ou a última hora, do pedaço: é ele que a correção troca. */
function ultimo(t: string, k: Parte, hoje: Dia, minuto: number): [number, number] | null {
  // "Dia 9 às 8h" lido a partir do 9 viraria "das 9 às 8": quem tem palavra de ligação antes começa por ela.
  const comeca = [...t.matchAll(/\S+/g)].map((m) => m.index).filter((i) => !/\b(?:dia|em|a|as|das|pras|de|daqui)\s+$/.test(plano(t.slice(0, i)))).reverse();
  let achou: [number, number] | null = null, parado = 0;
  for (const i of comeca) {
    const q = quandoDito(new Riscada(t.slice(i)), hoje, minuto), x = k === 'dia' ? (q.dia ?? q.naoServe) : (q.hora ?? q.turno);
    if (x?.trecho) {
      const a = t.lastIndexOf(x.trecho), f = a + x.trecho.length;
      if (!achou || (a < achou[0] && f >= achou[1])) (achou = [a, f]), (parado = 0);
    }
    if (achou && ++parado > 5) break;
  }
  return achou;
}
/**
 * Quem fala se corrige: "às 16h, não, às 17h". Vale a última, e a primeira sai da frase, do mesmo tipo que a segunda: hora por
 * hora, dia por dia, valor por valor, pessoa por pessoa. `so` é de quando só o dia e a hora se trocam, porque o resto é texto livre.
 */
export function emenda(frase: string, hoje: Dia, minuto: number, { so = false, quem = (_: string): string | undefined => undefined } = {}): Emendada {
  let t = frase, confere = false;
  for (let volta = 0; volta < 4; volta++) {
    const p = plano(t);
    let m = VOLTA.exec(p), seco = false, nega = false;
    if (!m && (m = SECO.exec(p))) (seco = true), (nega = Boolean(m[1]));
    if (!m) break;
    const antes = t.slice(0, m.index), cru = t.slice(m.index + m[0].length), depois = cru.slice(VERBO.exec(plano(cru))?.[0].length ?? 0);
    const q = quandoDito(new Riscada(depois), hoje, minuto), temDia = q.dia ?? q.naoServe, temHora = q.hora ?? q.turno;
    const cedo = (x: { trecho: string } | undefined): boolean => Boolean(x && plano(depois.slice(0, depois.indexOf(x.trecho))).split(/[^a-z]+/).every((w) => w.length < 3 || VAZIAS.has(w)) && !/\p{Lu}/u.test(depois.slice(1, depois.indexOf(x.trecho))));
    if (seco && !(cedo(temDia) || cedo(temHora))) break;
    const dela = (k: Parte): [number, number] | null => ultimo(antes, k, hoje, minuto);
    if (cedo(temDia) || cedo(temHora)) {
      const sai = [...(temHora && (cedo(temHora) || temDia) ? [dela('hora')] : []), ...(temDia && (cedo(temDia) || temHora) ? [dela('dia')] : [])].filter((x) => x !== null).sort((a, b) => b[0] - a[0]);
      if (seco && !sai.length) break;
      if (seco) confere = true;
      // "Às 17h, não às 16h": a que vale é a primeira.
      if (nega) {
        t = [antes, temHora && depois.replace(temHora.trecho, ''), ''].filter(Boolean).join(' ').replace(/\s+/g, ' ').trim();
        continue;
      }
      let a = antes;
      for (const [i, f] of sai) a = `${a.slice(0, i)} ${a.slice(f)}`;
      t = `${a.replace(/[\s,]+$/, '')} ${depois}`.replace(/\s+/g, ' ');
      continue;
    }
    if (so) break;
    const n = new RegExp(`^(?:(?:de|por|e|sao) )?(${NUMERO.source})( ?(?:reais|real|dias?|semanas?|minutos?|min|vezes|x|caixas?|unidades?)\\b)?`).exec(plano(depois));
    if (n) {
      const v = [...plano(antes).matchAll(new RegExp(`${NUMERO.source}( ?(?:reais|real|dias?|semanas?|minutos?|min|vezes|x|caixas?|unidades?)\\b)?`, 'g'))].at(-1);
      if (v) {
        const i = depois.indexOf(n[1]!), novo = depois.slice(i, i + n[1]!.length);
        t = `${antes.slice(0, v.index)}${novo}${n[2] ?? v[1] ?? ''}${antes.slice(v.index + v[0].length)} ${depois.slice(n[0].length).trim()}`.trim();
        continue;
      }
    }
    // "Com a Marina, não, com o Davi", "marca a Nair, aliás, a Rosa".
    const g = /^(?:(?:para|pra|pro|com|d[ao]|a|o|dona|seu|dra?\.?|doutora?) )*/.exec(plano(depois))![0], resto = depois.slice(g.length);
    const w = /^\p{L}{3,}(?: (?:d[aeo]s? )?\p{Lu}\p{L}+)*/u.exec(resto)?.[0];
    if (w && !VAZIAS.has(plano(w)) && !DO_TEMPO.test(plano(w))) {
      const com = /^com /.test(g) && [...antes.matchAll(/\bcom (?:(?:a|o|dra?\.?|doutora?) )*\p{L}+(?: \p{Lu}\p{L}+)*/giu)].at(-1);
      const dita = com ? undefined : quem(antes), i = com ? com.index : dita ? antes.lastIndexOf(dita) : -1;
      if (i >= 0) {
        t = `${antes.slice(0, i)}${com ? g : ''}${w}${antes.slice(i + (com ? com[0].length : dita!.length))} ${resto.slice(w.length).replace(/^[\s,]+/, '')}`.trim();
        continue;
      }
    }
    return { t, solta: t.slice(m.index).replace(/^[\s,.;]+/, ''), ...(confere && { confere }) };
  }
  return { t, ...(confere && { confere }) };
}
