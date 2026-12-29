import { semAcento } from '../../../nucleo/texto';
import type { Alimento } from '../tipos';

/**
 * O que a palavra de todo dia quer dizer na tabela. "Café" é o da xícara, e não o pó. Fora daqui, vale o mais parecido que já
 * vai pronto ao prato. O que só existe cru, ou só com uma palavra estranha que ninguém disse, volta para a pessoa escolher.
 */
const COMUM: [RegExp, string][] = [
  [/^cafe(zinho)?( (preto|puro|coado|passado|sem acucar))?$/, 'Café, infusão 10%'],
  [/^leite( (integral|de vaca|puro))?$/, 'Leite, de vaca, integral'],
  [/^leite desnatado$/, 'Leite, de vaca, desnatado, UHT'],
  [/^arroz( (branco|cozido))?$/, 'Arroz, tipo 1, cozido'],
  [/^arroz integral$/, 'Arroz, integral, cozido'],
  [/^feijao( cozido)?$/, 'Feijão, carioca, cozido'],
  [/^(file de |peito de )?frango( (grelhado|na chapa))?$/, 'Frango, peito, sem pele, grelhado'],
  [/^(file de |peito de )?frango cozido$/, 'Frango, peito, sem pele, cozido'],
  [/^(bife|carne)( (grelhad[oa]|na chapa|bovin[oa]|vermelha))?$/, 'Carne, bovina, patinho, sem gordura, grelhado'],
  [/^carne moida( cozida| refogada)?$/, 'Carne, bovina, acém, moído, cozido'],
  [/^ovo( (cozido|de galinha))?$/, 'Ovo, de galinha, inteiro, cozido, 10 minutos'],
  [/^ovo (frito|mexido)$/, 'Ovo, de galinha, inteiro, frito'],
  [/^pao( (frances|de sal))?$|^paozinho$/, 'Pão, trigo, francês'],
  [/^pao( de forma)? integral$/, 'Pão, trigo, forma, integral'],
  [/^manteiga$/, 'Manteiga, com sal'],
  [/^banana$/, 'Banana, prata, crua'],
  [/^maca$/, 'Maçã, Fuji, com casca, crua'],
  [/^laranja$/, 'Laranja, pêra, crua'],
  [/^suco de laranja$/, 'Laranja, pêra, suco'],
  [/^batata( (cozida|inglesa))?$/, 'Batata, inglesa, cozida'],
  [/^batata frita$/, 'Batata, inglesa, frita'],
  [/^(salada de )?alface$/, 'Alface, crespa, crua'],
  [/^(salada de )?tomate$/, 'Tomate, com semente, cru'],
  [/^queijo( (minas|branco|fresco))?$/, 'Queijo, minas, frescal'],
  [/^queijo mu[sc]arela$|^mu[sc]arela$/, 'Queijo, mozarela'],
];
/** Palavra que muda o prato inteiro: só vale se a pessoa disse. */
const ESTRANHA = ['po', 'condensado', 'coracao', 'figado', 'bucho', 'maionese', 'extrato', 'concentrado', 'tablete', 'enriquecida', 'fermentado', 'cabra', 'coco', 'codorna', 'charque', 'tofu'];
/** O que se come cozido. Fruta e folha cruas são o normal. */
const VAI_AO_FOGO = /cereais|carnes|leguminosas|pescados|ovos/;
const partes = (t: string): string[] => semAcento(t).split(/[^a-z0-9]+/).filter(Boolean);
const cru = (a: Alimento): boolean => VAI_AO_FOGO.test(semAcento(a.grupo)) && partes(a.nome).some((p) => /^cru[as]?s?$/.test(p));

export const naTabela = (dito: string): string | null => COMUM.find(([x]) => x.test(semAcento(dito).trim()))?.[1] ?? null;
/** Dos que servem, o que a pessoa quis dizer. A receita e o alimento da própria clínica vêm antes da tabela. */
export function escolhe(l: Alimento[], dito: string): Alimento | undefined {
  const d = partes(dito), disse = (p: string): boolean => d.some((x) => x === p || (x.length > 3 && p.startsWith(x.slice(0, -1))));
  const nota = (a: Alimento): number => {
    if (a.proprio) return semAcento(a.nome).trim() === semAcento(dito).trim() ? -2 : 0;
    const n = partes(a.nome);
    return n.some((p) => ESTRANHA.includes(p) && !disse(p)) || (cru(a) && !d.some((x) => /^cru/.test(x))) ? 9 : n[0] && disse(n[0]) ? 0 : 1;
  };
  const melhor = l.map((a, i) => ({ a, i, n: nota(a) })).sort((x, y) => x.n - y.n || x.i - y.i)[0];
  return melhor && melhor.n < 9 ? melhor.a : undefined;
}
