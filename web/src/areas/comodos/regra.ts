import { abertosEm, grauDe, nomeDo, type Achado, type Opcao } from '../mapas/regra';

/** O contrato é docs/API-AREAS.md, em A casa por cômodos. As listas são as mesmas de `areas/src/mapas.rs`. */
export type ComodoId = 'entrada' | 'sala' | 'corredor' | 'escada' | 'cozinha' | 'quarto' | 'banheiro' | 'quintal';
/** `chao` é o retângulo do cômodo na planta, em metros: x, y, largura e fundo. */
export interface Comodo { v: ComodoId; t: string; em: string; chao: [number, number, number, number]; riscos: Opcao[] }

const ESCURO: Opcao = { v: 'escuro', t: 'Pouca luz', faz: 'Lâmpada mais forte e luz de noite que acende sozinha.' };
const OUTRO: Opcao = { v: 'outro', t: 'Outro' };
/**
 * O que se costuma achar em cada cômodo e o que se costuma combinar. A base é a lista do Manual MSD para profissionais; o
 * que falta nela é de uso comum e pede leitura de terapeuta ocupacional.
 */
export const COMODOS: Comodo[] = [
  { v: 'entrada', t: 'Entrada', em: 'na entrada', chao: [0.4, 6, 2.6, 1.5], riscos: [
    { v: 'degrau', t: 'Degrau na porta', faz: 'Rampa curta, ou fita de cor forte na beira do degrau.' }, { v: 'tapete', t: 'Capacho solto', faz: 'Tirar o capacho, ou trocar por um com base que não escorrega.' },
    ESCURO, { v: 'sem_apoio', t: 'Sem apoio para entrar', faz: 'Barra ao lado da porta, na altura da mão.' }, { v: 'porta', t: 'Porta ou trinco difícil', faz: 'Trocar por maçaneta de alavanca.' }, OUTRO] },
  { v: 'sala', t: 'Sala', em: 'na sala', chao: [0, 3, 4.6, 3], riscos: [
    { v: 'tapete', t: 'Tapete solto', faz: 'Tirar o tapete, ou prender com fita dos dois lados.' }, { v: 'fio', t: 'Fio no caminho', faz: 'Passar o fio rente à parede e prender.' },
    { v: 'assento', t: 'Assento baixo ou sem braço', faz: 'Poltrona firme, mais alta e com braços.' }, { v: 'passagem', t: 'Passagem apertada', faz: 'Afastar os móveis e deixar o caminho livre.' }, ESCURO, OUTRO] },
  { v: 'corredor', t: 'Corredor', em: 'no corredor', chao: [0, 2.2, 6.2, 0.8], riscos: [
    { v: 'passagem', t: 'Coisas no caminho', faz: 'Tirar o que está no chão do corredor.' }, { v: 'escuro', t: 'Pouca luz', faz: 'Luz de noite com sensor, e interruptor nas duas pontas.' },
    { v: 'tapete', t: 'Passadeira solta', faz: 'Tirar a passadeira, ou prender nas bordas.' }, { v: 'sem_apoio', t: 'Sem corrimão', faz: 'Corrimão em um dos lados.' }, OUTRO] },
  { v: 'escada', t: 'Escada', em: 'na escada', chao: [6.2, 0, 1.8, 3], riscos: [
    { v: 'sem_apoio', t: 'Sem corrimão', faz: 'Corrimão dos dois lados, passando do primeiro e do último degrau.' }, { v: 'molhado', t: 'Degrau escorregadio', faz: 'Fita que não escorrega em todos os degraus.' },
    { v: 'escuro', t: 'Pouca luz', faz: 'Luz em cima e embaixo, com interruptor nas duas pontas.' }, { v: 'degrau', t: 'Degrau alto ou gasto', faz: 'Fita de cor na beira de cada degrau. Consertar o que está solto.' }, OUTRO] },
  { v: 'cozinha', t: 'Cozinha', em: 'na cozinha', chao: [4.6, 3, 3.4, 3], riscos: [
    { v: 'alcance', t: 'O de todo dia no alto', faz: 'Descer para a altura da cintura o que usa todo dia. Nada de subir em cadeira.' }, { v: 'molhado', t: 'Piso molhado na pia', faz: 'Tapete de borracha na pia e sapato de sola de borracha.' },
    { v: 'calor', t: 'Fogo e panela quente', faz: 'Cabo da panela virado para dentro, e as bocas de trás primeiro.' }, { v: 'passagem', t: 'Passagem apertada', faz: 'Tirar cadeira e banco do caminho.' }, ESCURO, OUTRO] },
  { v: 'quarto', t: 'Quarto', em: 'no quarto', chao: [2.6, 0, 3.6, 2.2], riscos: [
    { v: 'escuro', t: 'Escuro até o banheiro', faz: 'Luz de noite no caminho da cama ao banheiro.' }, { v: 'assento', t: 'Cama baixa ou alta demais', faz: 'Acertar a altura: sentado, os pés inteiros no chão.' },
    { v: 'tapete', t: 'Tapete ao lado da cama', faz: 'Tirar o tapete, ou prender com fita dos dois lados.' }, { v: 'alcance', t: 'Óculos e telefone longe', faz: 'Mesa ao lado da cama, com óculos, água e telefone.' }, { v: 'sem_apoio', t: 'Sem apoio para levantar', faz: 'Barra firme ao lado da cama.' }, OUTRO] },
  { v: 'banheiro', t: 'Banheiro', em: 'no banheiro', chao: [0, 0, 2.6, 2.2], riscos: [
    { v: 'sem_apoio', t: 'Sem barra de apoio', faz: 'Barra presa na parede, no box e ao lado do vaso.' }, { v: 'molhado', t: 'Box escorregadio', faz: 'Faixa que não escorrega no piso do box, e banco para o banho.' },
    { v: 'assento', t: 'Vaso baixo', faz: 'Assento elevado no vaso.' }, { v: 'porta', t: 'Trinco só por dentro', faz: 'Trinco que abre dos dois lados.' }, { v: 'tapete', t: 'Tapete solto', faz: 'Tapete com base que não escorrega, só fora do box.' }, ESCURO, OUTRO] },
  { v: 'quintal', t: 'Quintal', em: 'no quintal', chao: [3.6, 6, 4.4, 1.9], riscos: [
    { v: 'degrau', t: 'Piso irregular', faz: 'Acertar o piso no caminho que mais usa.' }, { v: 'molhado', t: 'Piso com limo', faz: 'Lavar o limo e não sair com o chão molhado.' }, { v: 'fio', t: 'Mangueira no chão', faz: 'Suporte de parede para a mangueira.' },
    { v: 'sem_apoio', t: 'Sem apoio', faz: 'Barra no caminho do varal.' }, ESCURO, OUTRO] },
];
export const comodoDe = (v: string): Comodo => COMODOS.find((c) => c.v === v) ?? COMODOS[0]!;
/** Todos os nomes, para um achado de um tipo que este cômodo não costuma ter. */
export const tiposDe = (v: string): Opcao[] => comodoDe(v).riscos;

// ---------------------------------------------------------------------------------------------------------
// A casa em três dimensões
// ---------------------------------------------------------------------------------------------------------
/** Uma caixa: canto, tamanho, altura do pé, e o risco que ela mostra. */
export interface Caixa { c: ComodoId; x: number; y: number; z: number; l: number; f: number; a: number; tom: number; tipo?: string; so?: 'resolvido' | 'aberto' }
export interface Ponto { x: number; y: number }
export interface Olho { giro: number; alto: number; escala: number; cx: number; cy: number; mx: number; my: number }
export const MEIO: Ponto = { x: 4, y: 3.8 };

/** Do metro para a tela. O giro é em volta do meio que o olho segue. */
export function projeta(o: Olho, x: number, y: number, z: number): Ponto {
  const c = Math.cos(o.giro), s = Math.sin(o.giro), dx = x - o.cx, dy = y - o.cy;
  return { x: o.mx + (dx * c - dy * s) * o.escala, y: o.my + ((dx * s + dy * c) * Math.sin(o.alto) - z * Math.cos(o.alto)) * o.escala };
}
/** O caminho de volta, para o chão. */
export function noChao(o: Olho, px: number, py: number): Ponto {
  const u = (px - o.mx) / o.escala, v = (py - o.my) / o.escala / Math.sin(o.alto), c = Math.cos(o.giro), s = Math.sin(o.giro);
  return { x: o.cx + u * c + v * s, y: o.cy - u * s + v * c };
}
export const ondeCaiu = (p: Ponto): ComodoId | null => COMODOS.find((c) => p.x >= c.chao[0] && p.x < c.chao[0] + c.chao[2] && p.y >= c.chao[1] && p.y < c.chao[1] + c.chao[3])?.v ?? null;
/** Quem está mais longe se desenha antes. */
export const fundo = (o: Olho, b: Caixa): number => (b.x + b.l / 2 - o.cx) * Math.sin(o.giro) + (b.y + b.f / 2 - o.cy) * Math.cos(o.giro) + b.z * 0.02;

const cx = (c: ComodoId, x: number, y: number, z: number, l: number, f: number, a: number, tom = 1, mais: Partial<Caixa> = {}): Caixa => ({ c, x, y, z, l, f, a, tom, ...mais });
/** Os móveis. O que tem `tipo` acende quando o risco daquele tipo está aberto ali. */
export const MOVEIS: Caixa[] = [
  cx('entrada', 1.05, 6.02, 0, 1.3, 0.55, 0.14, 1, { tipo: 'degrau' }), cx('entrada', 1.2, 6.65, 0, 1, 0.55, 0.03, 0, { tipo: 'tapete' }), cx('entrada', 2.6, 6.05, 0, 0.08, 0.5, 0.9, 0, { tipo: 'sem_apoio', so: 'resolvido' }),
  cx('sala', 1.1, 4, 0, 1.9, 1.2, 0.03, 0, { tipo: 'tapete' }), cx('sala', 0.2, 3.7, 0, 0.75, 1.8, 0.42, 1, { tipo: 'assento' }), cx('sala', 0.2, 3.7, 0.42, 0.22, 1.8, 0.4, 1, { tipo: 'assento' }),
  cx('sala', 1.6, 4.3, 0.03, 0.9, 0.6, 0.36, 2), cx('sala', 3.9, 4, 0, 0.4, 1.4, 0.5, 2, { tipo: 'passagem' }), cx('sala', 3.98, 4.2, 0.5, 0.08, 1, 0.55, 3), cx('sala', 2.6, 5.35, 0, 1.4, 0.06, 0.03, 3, { tipo: 'fio' }),
  cx('corredor', 1.9, 2.42, 0, 2.6, 0.4, 0.03, 0, { tipo: 'tapete' }), cx('corredor', 5.2, 2.3, 0, 0.45, 0.4, 0.45, 2, { tipo: 'passagem' }), cx('corredor', 3.2, 2.24, 0.8, 1.9, 0.05, 0.06, 0, { tipo: 'sem_apoio', so: 'resolvido' }),
  ...Array.from({ length: 8 }, (_, i) => cx('escada', 6.55, 2.55 - i * 0.32, 0, 1.2, 0.32, 0.17 * (i + 1), 1, { tipo: i % 2 ? 'degrau' : 'molhado' })), ...Array.from({ length: 4 }, (_, i) => cx('escada', 6.42, 0.31 + i * 0.64, 0, 0.06, 0.06, 2.3 - i * 0.34, 0, { tipo: 'sem_apoio', so: 'resolvido' })),
  cx('cozinha', 7.35, 3.2, 0, 0.55, 1.5, 0.88, 1, { tipo: 'molhado' }), cx('cozinha', 7.42, 3.5, 0.88, 0.4, 0.55, 0.03, 3), cx('cozinha', 7.35, 4.75, 0, 0.55, 0.65, 0.88, 2, { tipo: 'calor' }), cx('cozinha', 7.45, 4.85, 0.88, 0.16, 0.16, 0.05, 3), cx('cozinha', 7.45, 5.12, 0.88, 0.16, 0.16, 0.05, 3),
  cx('cozinha', 7.55, 3.2, 1.55, 0.36, 1.5, 0.5, 1, { tipo: 'alcance' }), cx('cozinha', 5.3, 4, 0.68, 1.1, 1.1, 0.06, 2), cx('cozinha', 5.8, 4.5, 0, 0.12, 0.12, 0.68, 2), cx('cozinha', 5.05, 4.35, 0, 0.36, 0.4, 0.44, 1, { tipo: 'passagem' }), cx('cozinha', 5.65, 5.2, 0, 0.4, 0.36, 0.44, 1, { tipo: 'passagem' }),
  cx('quarto', 3.3, 0.15, 0, 1.5, 1.75, 0.45, 1, { tipo: 'assento' }), cx('quarto', 3.3, 0.15, 0.45, 1.5, 0.12, 0.42, 2), cx('quarto', 3.45, 0.32, 0.45, 0.55, 0.36, 0.1, 0), cx('quarto', 4.1, 0.32, 0.45, 0.55, 0.36, 0.1, 0),
  cx('quarto', 4.9, 0.2, 0, 0.42, 0.42, 0.5, 2, { tipo: 'alcance' }), cx('quarto', 2.68, 0.75, 0, 0.55, 1.1, 0.03, 0, { tipo: 'tapete' }), cx('quarto', 5.55, 0.3, 0, 0.5, 1.4, 1.35, 1), cx('quarto', 4.84, 0.85, 0.3, 0.06, 0.5, 0.5, 0, { tipo: 'sem_apoio', so: 'resolvido' }),
  cx('banheiro', 0.1, 0.1, 0, 1, 1.05, 0.05, 0, { tipo: 'molhado' }), cx('banheiro', 1.1, 0.1, 0, 0.04, 1.05, 1.15, 0), cx('banheiro', 1.75, 0.12, 0, 0.42, 0.2, 0.75, 1, { tipo: 'assento' }), cx('banheiro', 1.77, 0.32, 0, 0.38, 0.45, 0.4, 1, { tipo: 'assento' }),
  cx('banheiro', 0.12, 1.55, 0, 0.5, 0.5, 0.82, 1), cx('banheiro', 1.45, 1.2, 0, 0.8, 0.5, 0.03, 0, { tipo: 'tapete' }), cx('banheiro', 2.4, 0.2, 0.72, 0.06, 0.75, 0.06, 0, { tipo: 'sem_apoio', so: 'resolvido' }), cx('banheiro', 0.06, 0.3, 0.8, 0.06, 0.7, 0.06, 0, { tipo: 'sem_apoio', so: 'resolvido' }),
  ...[0, 1, 2, 3].map((i) => cx('quintal', 4 + i * 0.72, 6.35 + (i % 2) * 0.12, 0, 0.55, 0.6, 0.05, 2, { tipo: i % 2 ? 'degrau' : 'molhado' })), cx('quintal', 7.3, 6.5, 0, 0.42, 0.42, 0.42, 2), cx('quintal', 7.34, 6.54, 0.42, 0.34, 0.34, 0.5, 3), cx('quintal', 4.4, 7.3, 0, 1.9, 0.06, 0.05, 3, { tipo: 'fio' }),
];
/** Paredes baixas, em pedaços curtos: assim a ordem de desenho não erra em nenhum giro. */
export const PAREDES: Caixa[] = (() => {
  const l: Caixa[] = [];
  const trecho = (c: ComodoId, x1: number, y1: number, x2: number, y2: number, a = 0.62): void => {
    const n = Math.max(1, Math.round(Math.hypot(x2 - x1, y2 - y1) / 0.5));
    for (let i = 0; i < n; i++) {
      const x = x1 + ((x2 - x1) * i) / n, y = y1 + ((y2 - y1) * i) / n;
      l.push(x1 === x2 ? cx(c, x - 0.04, y, 0, 0.08, (y2 - y1) / n, a, 1) : cx(c, x, y - 0.04, 0, (x2 - x1) / n, 0.08, a, 1));
    }
  };
  trecho('banheiro', 0, 0, 2.6, 0); trecho('quarto', 2.6, 0, 6.2, 0); trecho('escada', 6.2, 0, 8, 0); trecho('banheiro', 0, 0, 0, 2.2); trecho('corredor', 0, 2.2, 0, 3); trecho('sala', 0, 3, 0, 6);
  trecho('escada', 8, 0, 8, 3); trecho('cozinha', 8, 3, 8, 6); trecho('sala', 0, 6, 1, 6); trecho('sala', 2.4, 6, 4.6, 6); trecho('cozinha', 4.6, 6, 5.6, 6); trecho('cozinha', 6.6, 6, 8, 6);
  trecho('banheiro', 2.6, 0, 2.6, 2.2); trecho('quarto', 6.2, 0, 6.2, 2.2); trecho('banheiro', 0, 2.2, 1.6, 2.2); trecho('quarto', 3.6, 2.2, 6.2, 2.2); trecho('sala', 0, 3, 1.2, 3); trecho('sala', 2.4, 3, 4.6, 3); trecho('cozinha', 4.6, 3, 4.6, 4.2); trecho('cozinha', 4.6, 5.2, 4.6, 6); trecho('cozinha', 5.6, 3, 8, 3);
  return l;
})();

/** Como cada risco está em cada cômodo: aberto ganha de resolvido. */
export function estadoDos(l: Achado[]): Map<string, 'aberto' | 'resolvido'> {
  const m = new Map<string, 'aberto' | 'resolvido'>();
  for (const a of l) if (a.situacao === 'aberto' || !m.has(`${a.lugar}/${a.tipo}`)) m.set(`${a.lugar}/${a.tipo}`, a.situacao);
  return m;
}
/** O que resolveu some ou aparece: o tapete tirado sai, a barra colocada entra. */
export function aparece(b: Caixa, e: Map<string, 'aberto' | 'resolvido'>): boolean {
  const x = b.tipo ? e.get(`${b.c}/${b.tipo}`) : undefined;
  if (b.so) return x === b.so;
  return !(x === 'resolvido' && ['tapete', 'fio', 'passagem'].includes(b.tipo!));
}
/** O texto da evolução, cômodo por cômodo, só com o que está aberto. */
export function emTexto(l: Achado[]): string {
  return COMODOS.map((c) => {
    const a = abertosEm(l, c.v);
    return a.length ? `${c.t}: ${a.map((x) => `${nomeDo(x, c.riscos).toLowerCase()}${x.grau ? ` (${grauDe(x.grau)})` : ''}${x.combinado ? `, combinado: ${x.combinado.replace(/\.$/, '').toLowerCase()}` : ''}`).join('; ')}.` : '';
  }).filter(Boolean).join('\n');
}
