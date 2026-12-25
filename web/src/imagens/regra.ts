import { escreve } from '../areas/numero';
import type { Curto, Dados, Estudo, Imagem, Marca, NoTempo, Ponto, TipoMarca, Unidade } from './tipos';

/** Como cada tipo de exame se chama. As duas letras são do DICOM, e ninguém precisa conhecê-las. */
export const TIPOS: [string, string][] = [
  ['US', 'Ultrassom'], ['DX', 'Raio-x'], ['CT', 'Tomografia'], ['MR', 'Ressonância'], ['MG', 'Mamografia'],
  ['ES', 'Endoscopia'], ['OP', 'Fundo de olho'], ['ECG', 'Eletrocardiograma'], ['IO', 'Raio-x de dente'], ['PX', 'Panorâmica'],
];
const OUTROS: Record<string, string> = { CR: 'Raio-x', RF: 'Raio-x', XA: 'Raio-x', IVUS: 'Ultrassom', DOC: 'Documento', SR: 'Relatório', OT: 'Imagem', XC: 'Foto', PT: 'PET', NM: 'Cintilografia', OCT: 'Tomografia do olho', EPS: 'Eletrocardiograma' };
export const tipoDe = (m: string | null): string => TIPOS.find((t) => t[0] === m)?.[1] ?? (m && OUTROS[m]) ?? 'Exame de imagem';
/** Os exames que cada profissão pede, na ordem em que pede. */
const PEDE: Record<string, string[]> = {
  medica: ['US', 'DX', 'CT', 'MR', 'MG', 'ES', 'OP', 'ECG'], odonto: ['PX', 'IO', 'CT'],
  veterinaria: ['US', 'DX', 'CT', 'MR', 'ES', 'OP', 'ECG'], fisioterapia: ['DX', 'US', 'MR', 'CT'],
};
/** Uma profissão não vê o exame da outra. */
export function tiposDe(areas: readonly string[]): [string, string][] {
  const l = [...new Set(areas.flatMap((a) => PEDE[a] ?? []))];
  return l.length ? l.map((m) => [m, tipoDe(m)]) : TIPOS;
}
export const PRONTOS: Record<string, string[]> = {
  US: ['Abdome total', 'Rins e vias urinárias', 'Tireoide', 'Pélvico', 'Obstétrico', 'Mamas', 'Partes moles'],
  DX: ['Tórax PA e perfil', 'Coluna lombar', 'Joelho', 'Ombro', 'Mão e punho', 'Seios da face'],
  CT: ['Crânio', 'Tórax', 'Abdome e pelve', 'Seios da face'],
  MR: ['Joelho', 'Coluna lombar', 'Ombro', 'Crânio'],
  IO: ['Periapical', 'Interproximal'],
  PX: ['Panorâmica'],
  ECG: ['Eletrocardiograma de repouso'],
};
export const PRONTOS_BICHO: Record<string, string[]> = { US: ['Abdome', 'Gestação', 'Coração'], DX: ['Tórax', 'Quadril e pelve', 'Coluna', 'Membro'], CT: ['Crânio', 'Coluna'] };
export const nomeDo = (e: { modalidade: string | null; descricao: string | null }): string => e.descricao ?? tipoDe(e.modalidade);

/**
 * Quantos milímetros vale um ponto, na largura e na altura, ali onde a medida está. O servidor faz a mesma conta em
 * `servidor/crates/imagens/src/marcas.rs`, e os dois leem os mesmos exemplos.
 */
export function escala(d: Dados, p: Ponto[]): Ponto | null {
  if (d.regioes) {
    // No ultrassom cada região tem a sua: a medida precisa caber inteira numa só, e ela precisa estar em centímetros.
    const r = d.regioes.find((x) => p.every(([a, b]) => a >= x.x0 && a <= x.x1 + 1 && b >= x.y0 && b <= x.y1 + 1) && x.ux === 3 && x.uy === 3);
    return r ? [r.dx * 10, r.dy * 10] : null;
  }
  return d.espaco ? [d.espaco[1], d.espaco[0]] : null;
}
/** Se medir ali dá milímetro. É o que a tela diz antes de a pessoa começar. */
export const temEscala = (d: Dados): boolean => (d.regioes ? d.regioes.some((r) => r.ux === 3 && r.uy === 3) : Boolean(d.espaco));

export function conta(tipo: TipoMarca, d: Dados, p: Ponto[]): { valor: number; unidade: Unidade } | null {
  const e = escala(d, p);
  const anda = (a: Ponto, b: Ponto, k: Ponto): Ponto => [(b[0] - a[0]) * k[0], (b[1] - a[1]) * k[1]];
  if (tipo === 'distancia' && p.length === 2 && e) return { valor: Math.hypot(...anda(p[0]!, p[1]!, e)), unidade: 'mm' };
  if (tipo === 'elipse' && p.length === 2 && e) {
    const [x, y] = anda(p[0]!, p[1]!, e);
    return { valor: (Math.PI / 4) * Math.abs(x) * Math.abs(y), unidade: 'mm2' };
  }
  if (tipo === 'angulo' && p.length === 3) {
    // O ângulo não precisa de milímetro, só da proporção do ponto.
    const k: Ponto = e ?? (d.aspecto ? [d.aspecto[1], d.aspecto[0]] : [1, 1]);
    const [u, v] = [anda(p[1]!, p[0]!, k), anda(p[1]!, p[2]!, k)];
    return { valor: Math.abs((Math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]) * 180) / Math.PI), unidade: 'graus' };
  }
  return null;
}
/** Com uma casa, como se lê em voz alta. Acima de um centímetro, em centímetros. */
export function diz(valor: number | null, unidade: Unidade | null): string {
  if (valor === null || !unidade) return 'sem escala';
  if (unidade === 'graus') return `${escreve(valor, 0)} graus`;
  if (unidade === 'mm') return valor < 10 ? `${escreve(valor, 1)} mm` : `${escreve(valor / 10, 1)} cm`;
  return valor < 100 ? `${escreve(valor, 0)} mm²` : `${escreve(valor / 100, 1)} cm²`;
}
/** O que fica escrito junto da linha, na imagem. */
export function rotulo(m: Pick<Marca, 'tipo' | 'nome' | 'valor' | 'unidade'>): string {
  if (m.tipo === 'nota') return m.nome ?? '';
  return [m.nome, diz(m.valor, m.unidade)].filter(Boolean).join(' ');
}
export const NOME_TIPO: Record<TipoMarca, string> = { distancia: 'Distância', angulo: 'Ângulo', elipse: 'Área', nota: 'Nota' };

/** A frase que entra na evolução. Diz o que se mediu, em qual exame, e o quanto mudou. Não diz o que isso quer dizer. */
export function frase(m: Pick<Marca, 'tipo' | 'nome' | 'valor' | 'unidade'>, exame: string, dia: string, antes?: { valor: number; dia: string }): string {
  const oque = m.nome ?? NOME_TIPO[m.tipo];
  if (m.tipo === 'nota') return `${exame} de ${dia}: ${oque}.`;
  const v = m.valor === null ? 'medida sem escala' : diz(m.valor, m.unidade);
  const era = antes && m.valor !== null ? ` Em ${antes.dia} media ${diz(antes.valor, m.unidade)}.` : '';
  return `${exame} de ${dia}: ${oque.charAt(0).toLowerCase()}${oque.slice(1)}, ${v}.${era}`;
}
/** A mesma medida na visita anterior a este exame. */
export function anterior(linhas: NoTempo[], nome: string | null, unidade: Unidade | null, estudo: string): { valor: number; feito_em: string } | undefined {
  const l = linhas.find((x) => x.unidade === unidade && x.pontos.some((p) => p.estudo_id === estudo) && x.nome.toLowerCase() === nome?.toLowerCase());
  const i = l?.pontos.findIndex((p) => p.estudo_id === estudo) ?? -1;
  return i > 0 ? l!.pontos[i - 1] : undefined;
}

/** Onde a imagem está na tela. `zoom` 1 é a imagem inteira; `x` e `y` são pontos da tela a partir do meio. */
export interface Olho { zoom: number; x: number; y: number; giro: 0 | 1 | 2 | 3; espelho: boolean }
export const RETO: Olho = { zoom: 1, x: 0, y: 0, giro: 0, espelho: false };
/** Da imagem para a tela: `a c e / b d f`, como no SVG. */
export type Mapa = [number, number, number, number, number, number];
/** O ponto da imagem nem sempre é quadrado. Devolve quanto esticar a altura. */
export function estica(d: Dados): number {
  const r = d.regioes?.find((x) => x.ux === 3 && x.uy === 3);
  const k = d.espaco ? d.espaco[0] / d.espaco[1] : d.aspecto ? d.aspecto[0] / d.aspecto[1] : r ? r.dy / r.dx : 1;
  return k > 0.05 && k < 20 ? k : 1;
}
export function mapa(o: Olho, w: number, h: number, alto: number, tela: { w: number; h: number }): Mapa {
  const deitada = o.giro % 2 === 1;
  const [lw, lh] = deitada ? [h * alto, w] : [w, h * alto];
  const k = Math.min(tela.w / lw, tela.h / lh) * o.zoom;
  const [c, s] = ([[1, 0], [0, 1], [-1, 0], [0, -1]] as const)[o.giro];
  const e = o.espelho ? -1 : 1;
  const [a, b, cc, d] = [c * k * e, s * k * e, -s * k * alto, c * k * alto];
  return [a, b, cc, d, tela.w / 2 + o.x - (a * w + cc * h) / 2, tela.h / 2 + o.y - (b * w + d * h) / 2];
}
export const paraTela = (m: Mapa, [x, y]: Ponto): Ponto => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
export function paraImagem(m: Mapa, [x, y]: Ponto): Ponto {
  const det = m[0] * m[3] - m[1] * m[2] || 1;
  const [u, v] = [x - m[4], y - m[5]];
  return [(m[3] * u - m[2] * v) / det, (m[0] * v - m[1] * u) / det];
}
export const ZOOM = { min: 0.5, max: 24 };
/** Chega mais perto sem tirar do lugar o ponto que está embaixo do dedo. */
export function aproxima(o: Olho, vezes: number, em: Ponto, tela: { w: number; h: number }): Olho {
  const zoom = Math.max(ZOOM.min, Math.min(ZOOM.max, o.zoom * vezes));
  const k = zoom / o.zoom;
  const [cx, cy] = [em[0] - tela.w / 2, em[1] - tela.h / 2];
  return { ...o, zoom, x: cx - (cx - o.x) * k, y: cy - (cy - o.y) * k };
}

export interface Janela { c: number; l: number }
/** A janela que o aparelho pediu. Sem ela, a dos valores que a imagem tem. */
export function janelaDe(d: Dados, faixa: [number, number] | null): Janela {
  const j = d.janelas?.[0];
  if (j) return { c: j[0], l: j[1] };
  if ((d.bits ?? 8) <= 8 && !d.vezes) return { c: 127.5, l: 255 };
  return faixa ? { c: (faixa[0] + faixa[1]) / 2, l: Math.max(1, faixa[1] - faixa[0]) } : { c: 2048, l: 4096 };
}
export const escura = (d: Dados): boolean => (d.foto === 'MONOCHROME1') !== Boolean(d.avesso);

/** O tempo de cada quadro. Sem o ritmo do aparelho, a tela diz que o ritmo é nosso. */
export const ritmo = (d: Dados): { ms: number; dele: boolean } => (d.ms ? { ms: d.ms, dele: true } : { ms: 66, dele: false });

/** O que este visor não abre, em palavras. Vazio quando abre. */
const APERTO: Record<string, string> = {
  '1.2.840.10008.1.2': '', '1.2.840.10008.1.2.1': '', '1.2.840.10008.1.2.5': '', '1.2.840.10008.1.2.4.50': '', '1.2.840.10008.1.2.4.57': '', '1.2.840.10008.1.2.4.70': '',
  '1.2.840.10008.1.2.4.51': 'JPEG de 12 bits', '1.2.840.10008.1.2.4.80': 'JPEG-LS', '1.2.840.10008.1.2.4.81': 'JPEG-LS', '1.2.840.10008.1.2.4.90': 'JPEG 2000', '1.2.840.10008.1.2.4.91': 'JPEG 2000',
};
export function naoAbre(i: Pick<Imagem, 'formato' | 'dados'>): string {
  if (i.formato !== 'dicom' || i.dados.pdf) return '';
  const d = i.dados;
  if (!d.pixels && !d.partes?.length) return 'Este arquivo não traz imagem. Pode ser um relatório do aparelho.';
  const q = APERTO[d.sintaxe ?? ''] ?? (/4\.10[0-8]$/.test(d.sintaxe ?? '') ? 'vídeo' : 'outro jeito');
  if (q) return `O aparelho gravou em ${q}, que este visor ainda não abre. Baixe e abra no programa dele, ou configure o aparelho para enviar sem compressão.`;
  if (![8, 16].includes(d.bits ?? 8)) return `A imagem tem ${d.bits} bits por ponto, que este visor ainda não abre. Baixe o arquivo.`;
  return '';
}

/** Todas as imagens do exame em fila, na ordem do aparelho. */
export const fila = (e: Estudo): Imagem[] => e.series.flatMap((s) => s.imagens);

/**
 * Cada visita no seu lugar da linha, de 0 a 1. A distância segue o tempo, mas ninguém fica em cima de ninguém: `folga`
 * é o mínimo entre dois vizinhos.
 */
export function naLinha(datas: string[], folga: number): number[] {
  const t = datas.map((d) => Date.parse(d)), n = t.length;
  if (n < 2) return t.map(() => 1);
  const [a, z] = [Math.min(...t), Math.max(...t)];
  const f = Math.min(folga, 1 / (n - 1));
  // O que sobra depois da folga mínima se divide conforme o tempo que passou.
  const livre = 1 - f * (n - 1);
  const ordem = t.map((_, i) => i).sort((x, y) => t[x]! - t[y]! || x - y);
  const saiu: number[] = [];
  ordem.forEach((i, k) => (saiu[i] = f * k + (z > a ? ((t[i]! - a) / (z - a)) * livre : (k / (n - 1)) * livre)));
  return saiu;
}
/** Chegou há pouco e foi feito há pouco. Exame antigo que alguém mandou hoje não é "de agora". */
export const chegouAgora = (e: Pick<Curto, 'chegou_em' | 'feito_em'>, agora: number): boolean =>
  agora - Date.parse(e.chegou_em) < 10 * 60_000 && Math.abs(Date.parse(e.chegou_em) - Date.parse(e.feito_em)) < 12 * 3600_000;
/** Quanto tem dentro. Um filme se conta em quadros, várias imagens se contam em imagens. */
export const quanto = (e: Pick<Curto, 'imagens' | 'quadros'>): string =>
  e.imagens > 1 || e.quadros <= 1 ? `${e.imagens} ${e.imagens === 1 ? 'imagem' : 'imagens'}` : `${e.quadros} quadros`;
