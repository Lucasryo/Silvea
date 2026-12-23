import type { Dia, Id, Instante } from '../../nucleo/tipos';

export type TipoLaco = 'proximo' | 'distante' | 'conflito' | 'rompido' | 'casal' | 'separado' | 'filho' | 'cuida';
export interface PessoaDoMapa { id: Id; nome: string; papel: string | null; geracao: number; idade: number | null; falecida: boolean; x: number; y: number }
export interface Laco { de: Id; para: Id; tipo: TipoLaco; nota: string | null }
export interface Mapa { pessoas: PessoaDoMapa[]; lacos: Laco[] }
export interface MapaGuardado extends Mapa { id: Id | null; quando: Instante | null; versao: number; nota: string | null; mapas: { id: Id; de: { id: Id; nome: string }; minha: boolean; quando: Instante; versao: number }[] }
export interface DiaDoMapa { dia: Dia; quando: Instante; versao: number; pessoas: number; lacos: number }

export const LACOS: Record<TipoLaco, { nome: string; diz: string }> = {
  proximo: { nome: 'Próximos', diz: 'linha dupla' },
  distante: { nome: 'Distantes', diz: 'pontilhada' },
  conflito: { nome: 'Em conflito', diz: 'zigue-zague' },
  rompido: { nome: 'Não se falam', diz: 'linha cortada' },
  casal: { nome: 'Casal', diz: 'linha grossa' },
  separado: { nome: 'Separados', diz: 'linha grossa cortada' },
  filho: { nome: 'Pai ou mãe e filho', diz: 'linha simples' },
  cuida: { nome: 'Cuida de', diz: 'seta' },
};
/** O papel diz em que altura a pessoa entra no mapa: avós em cima, filhos embaixo, quem é de fora na mesma linha. */
const PAPEIS: [RegExp, string, number][] = [
  [/^av[óô]s?$|^bisav[óô]$/, '', -2], [/^(m[ãa]e|pai|madrasta|padrasto|sogr[oa]|ti[oa]|madrinha|padrinho)$/, '', -1],
  [/^(filh[oa]|entead[oa]|sobrinh[oa]|afilhad[oa])$/, '', 1], [/^net[oa]$/, '', 2],
  [/^(irm[ãa]o?|marido|esposa|espos[oa]|mulher|namorad[oa]|noiv[oa]|companheir[oa]|ex|ex-?(?:marido|mulher|namorad[oa]|espos[oa])|prim[oa]|cunhad[oa]|amig[oa]|chefe|colega|vizinh[oa]|professor[a]?|terapeuta|cachorro|gat[oa])$/, '', 0],
];
const LACO: [RegExp, TipoLaco][] = [
  [/^(pr[óo]xim[oa]s?|muito pr[óo]xim[oa]s?|unid[oa]s?|se d[ãa]o bem)$/, 'proximo'], [/^(distantes?|longe|afastad[oa]s?)$/, 'distante'],
  [/^(conflito|em conflito|brigad?[oa]?s?|brigam|brigam muito|discutem)$/, 'conflito'], [/^(rompid[oa]s?|n[ãa]o se falam|cortou)$/, 'rompido'],
  [/^(cuida|cuida d[oa]|cuidador[a]?|cuida del[ea])$/, 'cuida'],
];
const CASAL = /^(marido|esposa|espos[oa]|mulher|namorad[oa]|noiv[oa]|companheir[oa])$/;
const cap = (t: string): string => t.charAt(0).toUpperCase() + t.slice(1);
export interface Lida { nome: string; papel: string | null; geracao: number; idade: number | null; falecida: boolean; tipo: TipoLaco }

/** "mãe Rosa, próxima" ou "irmão Caio, não se falam". Só tira o que reconhece; o resto é o nome. */
export function lePessoa(linha: string): Lida | null {
  const partes = linha.trim().split(/\s*,\s*/).filter(Boolean);
  if (!partes.length) return null;
  const palavras = partes[0]!.split(/\s+/);
  const p0 = palavras[0]!.toLowerCase();
  const papel = PAPEIS.find(([r]) => r.test(p0));
  let dito = p0;
  if (papel) {
    palavras.shift();
    // "terapeuta de antes Célia": o que explica o papel é do papel. "Irmã da Rita" não diz o nome de ninguém: fica inteiro.
    const liga = /^(d[eoa]s?|mais)$/;
    if (liga.test(palavras[0] ?? '')) {
      const n = palavras.findIndex((x) => /^\p{Lu}/u.test(x));
      dito = [p0, ...palavras.splice(0, n < 0 || liga.test(palavras[n - 1]!) ? palavras.length : n)].join(' ');
    }
  }
  let falecida = false;
  let idade: number | null = null;
  let tipo: TipoLaco | null = null;
  const sobra: string[] = [];
  for (const x of partes.slice(1)) {
    const t = x.toLowerCase();
    const l = LACO.find(([r]) => r.test(t));
    const i = /^(\d{1,3})(?: anos?)?$/.exec(t);
    if (i && Number(i[1]) <= 130) idade = Number(i[1]);
    else if (/^(falecid[oa]|faleceu|morreu)$/.test(t)) falecida = true;
    else if (l) tipo = l[1];
    else sobra.push(x);
  }
  const nome = cap([palavras.join(' '), ...sobra].filter(Boolean).join(', ')) || cap(dito);
  return { nome, papel: papel ? (palavras.length ? dito : p0) : null, idade, geracao: papel?.[2] ?? 0, falecida, tipo: tipo ?? (/^ex/.test(p0) ? 'separado' : CASAL.test(p0) ? 'casal' : /^(pai|m[ãa]e|filh[oa])$/.test(p0) ? 'filho' : 'proximo') };
}
export const ALTURA = (g: number): number => 0.5 + g * 0.205;
/** Quanto um ponto está longe da linha entre dois outros, com a largura contada na proporção da mesa. */
function daLinha(p: { x: number; y: number }, a: { x: number; y: number }, b: { x: number; y: number }): number {
  const k = 1.4, dx = (b.x - a.x) * k, dy = b.y - a.y, L = dx * dx + dy * dy;
  const t = L ? Math.min(1, Math.max(0, ((p.x - a.x) * k * dx + (p.y - a.y) * dy) / L)) : 0;
  return Math.hypot((p.x - a.x) * k - t * dx, p.y - a.y - t * dy);
}
const MEIO = { x: 0.5, y: 0.5 };
/** Lugar livre na altura da geração, perto do meio e sem pôr ninguém em cima do laço de outra pessoa. */
export function lugar(m: Mapa, geracao: number): { x: number; y: number } {
  const y = ALTURA(geracao);
  let melhor = { x: 0.5, y }, menos = Infinity;
  for (const ny of geracao ? [y, y - Math.sign(geracao) * 0.07] : [0.43, 0.57, 0.36, 0.64]) for (let i = 1; i <= 17; i++) {
    const c = { x: 0.05 + i * 0.05, y: ny };
    let custo = Math.abs(c.x - 0.5) + Math.abs(ny - y) * 0.3 + (Math.abs(c.x - 0.5) < 0.08 ? 1.2 : 0);
    for (const p of m.pessoas) {
      custo += Math.max(0, 0.24 - daLinha(c, p, p)) * 30;
      if (Math.hypot(p.x - 0.5, p.y - 0.5) > 0.02) custo += (Math.max(0, 0.11 - daLinha(p, MEIO, c)) + Math.max(0, 0.11 - daLinha(c, MEIO, p))) * 20;
    }
    if (custo < menos) [melhor, menos] = [c, custo];
  }
  return melhor;
}

/** O desenho do laço entre dois pontos, já fora do raio das pessoas. A forma da linha diz o tipo: cor nenhuma precisa dizer. */
export function traco(tipo: TipoLaco, a: { x: number; y: number }, b: { x: number; y: number }, raio: number): string {
  const dx = b.x - a.x, dy = b.y - a.y, L = Math.hypot(dx, dy);
  if (L <= raio * 2) return '';
  const u = { x: dx / L, y: dy / L }, n = { x: -u.y, y: u.x };
  const p = (t: number, s = 0): string => `${(a.x + u.x * t + n.x * s).toFixed(1)} ${(a.y + u.y * t + n.y * s).toFixed(1)}`;
  const de = raio + 3, ate = L - raio - 3;
  if (tipo === 'proximo') return `M${p(de, -2.5)}L${p(ate, -2.5)}M${p(de, 2.5)}L${p(ate, 2.5)}`;
  if (tipo === 'conflito') {
    const k = Math.max(4, 2 * Math.round((ate - de) / 18));
    return `M${p(de)}${Array.from({ length: k - 1 }, (_, i) => `L${p(de + ((ate - de) * (i + 1)) / k, i % 2 ? -6 : 6)}`).join('')}L${p(ate)}`;
  }
  if (tipo === 'separado') {
    const m = (de + ate) / 2;
    return `M${p(de)}L${p(ate)}M${p(m - 6, 8)}L${p(m, -8)}M${p(m, 8)}L${p(m + 6, -8)}`;
  }
  if (tipo === 'rompido') {
    const m = (de + ate) / 2;
    return `M${p(de)}L${p(m - 7)}M${p(m + 7)}L${p(ate)}M${p(m - 9, 8)}L${p(m - 3, -8)}M${p(m + 3, 8)}L${p(m + 9, -8)}`;
  }
  if (tipo === 'cuida') return `M${p(de)}L${p(ate)}M${p(ate - 9, 6)}L${p(ate)}L${p(ate - 9, -6)}`;
  return `M${p(de)}L${p(ate)}`;
}
/** O mapa contado em palavras, para quem ouve a tela e para conferir o desenho. */
export function emPalavras(m: Mapa, dela: string): string[] {
  const nome = (id: Id): string => m.pessoas.find((p) => p.id === id)?.nome ?? dela;
  return m.lacos.map((l) => (l.tipo === 'cuida' ? `${nome(l.de)} cuida de ${nome(l.para)}` : l.tipo === 'casal' ? `${nome(l.de)} e ${nome(l.para)} são um casal` : l.tipo === 'separado' ? `${nome(l.de)} e ${nome(l.para)} se separaram` : l.tipo === 'filho' ? `${nome(l.de)} e ${nome(l.para)}: pai ou mãe e filho` : `${nome(l.de)} e ${nome(l.para)}: ${LACOS[l.tipo].nome.toLowerCase()}`) + (l.nota ? `. ${l.nota}` : ''));
}
