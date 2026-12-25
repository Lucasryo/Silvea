import { pal } from '../areas/palavras.svelte';
import type { Regra } from '../gestao/tipos';
import { somaDias } from '../nucleo/tempo';
import type { Dia, Id, Instante } from '../nucleo/tipos';

/** A rotina é uma regra com passos. O contrato está em docs/API-GESTAO.md, em Rotinas. */
export type Nivel = 'mostra' | 'prepara' | 'sozinha';
export type Para = 'recepcao' | 'quem' | 'financeiro' | 'gerencia';
export interface Passo { n?: number; dias?: number; hora?: number; min?: number; fazer: 'mensagem' | 'tarefa'; para?: Para; texto?: string }
export type Rotina = Regra & { nivel: Nivel; passos: Passo[]; parou?: { em: Instante; ia: number; normal: number; porque: string } };
export const ehRotina = (r: Regra): r is Rotina => r.acao === 'rotina';
export interface Pronta {
  id: string;
  nome: string;
  serve: string;
  quando: string;
  para_quando: string;
  lado: 'antes' | 'depois' | 'logo' | 'dois';
  teto: Nivel;
  porque_teto: string | null;
  convite: boolean;
  de_casa: boolean;
  passos: (Passo & { texto_da_casa: string })[];
  escolhas: { horas: { hora: number; texto: string }[]; min: { min: number; texto: string }[] };
}
export interface Freios { semana: number; dia: number; de: number; ate: number }
export interface Catalogo { prontas: Pronta[]; voz: { um: string; dono: string; ato: string }; lacunas: { id: string; texto: string }[]; paradas: boolean; whatsapp: boolean; freios: Freios }
export interface Trecho { de: number; ate: number; o_que: 'o_que' | 'quando' | 'nivel' }
export interface Lido { entendi: boolean; tipo: 'rotina' | 'regra' | null; quando?: string; limite?: number | null; acao?: string; passos?: Passo[]; nivel?: Nivel; profissional_id?: Id | null; frase?: string; trechos: Trecho[]; faltou: string[]; sobrou: string[]; avisos: string[] }
export interface Ponto { dia: Dia; min: number; vai: number; tarefa: number; segura: number }
export interface CasoDaProva { quando: Instante; nome: string | null; paciente_id: Id | null; passo: number; faz: 'mensagem' | 'tarefa'; que: 'vai' | 'segura' | 'espera'; porque: string | null; texto: string | null }
export interface Prova {
  frase: string;
  dias: number;
  de: Dia;
  ate: Dia;
  mensagens: number;
  tarefas: number;
  pessoas: number;
  segurou: number;
  esperou: number;
  motivos: { texto: string; quantos: number }[];
  pararam: number;
  maior_dia: { dia: Dia; quantos: number } | null;
  pontos: Ponto[];
  exageros: { nome: string | null; seriam: number; em_dias: number; recebe: number; horas: Instante[] }[];
  quantos_exageros: number;
  fatos: string[];
  casos: CasoDaProva[];
  freios: Freios;
}
export interface CasoFeito {
  id: Id;
  dia: Dia;
  quando: Instante;
  passo: number;
  situacao: 'mostrou' | 'fez' | 'segurou' | 'retirou' | 'desfeito';
  porque: string | null;
  paciente_id: Id | null;
  nome: string | null;
  texto: string | null;
  mensagem: 'pronta' | 'aprovada' | 'enviada' | 'falhou' | 'cancelada' | null;
  tarefa: string | null;
  tarefa_feita: boolean;
  voltou_em: Instante | null;
  da_para_voltar: boolean;
}
export interface Feito { regra_id: Id; quando: string; nome: string; frase: string; mensagens: number; tarefas: number; mostrou: number; segurou: number; retirou: number; desfeitos: number; esperam: number; sairam: number; voltaram: number; voltou: string | null; casos: CasoFeito[] }
export interface Feitos { de: Dia; ate: Dia; frase: string | null; paradas: boolean; whatsapp: boolean; itens: Feito[]; cortada: boolean }

export const NIVEIS: { v: Nivel; t: string; diz: string }[] = [
  { v: 'mostra', t: 'Só mostra', diz: 'Diz o que faria. Nada é criado nem enviado.' },
  { v: 'prepara', t: 'Espera o sim', diz: 'Deixa a mensagem escrita. Alguém lê e manda.' },
  { v: 'sozinha', t: 'Faz sozinha', diz: 'Manda na hora certa, dentro dos freios.' },
];
export const cabeNivel = (n: Nivel, teto: Nivel): boolean => NIVEIS.findIndex((x) => x.v === n) <= NIVEIS.findIndex((x) => x.v === teto);

/** `16h`, `9h30`: como a frase do servidor escreve. */
export const relogio = (m: number): string => (m % 60 ? `${Math.floor(m / 60)}h${String(m % 60).padStart(2, '0')}` : `${m / 60}h`);
const conta = (n: number, um: string, uns: string): string => `${n} ${n === 1 ? um : uns}`;
export function tempo(n: number): string {
  if (n >= 2880 && n % 1440 === 0) return conta(n / 1440, 'dia', 'dias');
  if (n < 60) return conta(n, 'minuto', 'minutos');
  return n % 60 ? `${conta(Math.floor(n / 60), 'hora', 'horas')} e ${conta(n % 60, 'minuto', 'minutos')}` : conta(n / 60, 'hora', 'horas');
}
export function diaDoPasso(d: number): string {
  if (d === 0) return 'no mesmo dia';
  if (d === -1) return 'no dia anterior';
  if (d === 1) return 'no dia seguinte';
  return d < 0 ? `${-d} dias antes` : `${d} dias depois`;
}
export const quandoDoPasso = (p: Passo): string => (p.min === undefined ? diaDoPasso(p.dias ?? 0) : `${tempo(Math.abs(p.min))} ${p.min < 0 ? 'antes' : 'depois'}`);
/** Quem trabalha sozinha recebe as próprias tarefas: não há recepção para onde mandar. */
const EQUIPE: Record<Para, string> = { get recepcao() { return pal.sozinho ? 'você' : 'a recepção'; }, quem: 'quem atende', financeiro: 'o financeiro', gerencia: 'a gerência' };
export const quemRecebe = (p: Passo, dono: string): string => (p.fazer === 'mensagem' ? `uma mensagem para o ${dono}` : `uma tarefa para ${EQUIPE[p.para ?? 'recepcao']}`);
/** A mesma ordem do servidor: sem saber a hora do acontecido, vale o meio-dia. */
export const ordemDo = (p: Passo): number => p.min ?? (p.dias ?? 0) * 1440 + (p.hora ?? 720) - 720;
export const emOrdem = (l: Passo[]): Passo[] => [...l].sort((a, b) => ordemDo(a) - ordemDo(b));
/** Os dias que fazem sentido oferecer para o lado da rotina. */
export function diasPara(lado: Pronta['lado']): number[] {
  if (lado === 'logo') return [];
  if (lado === 'antes') return [-7, -3, -2, -1, 0];
  const depois = [0, 1, 2, 3, 5, 7, 10, 15, 30];
  return lado === 'dois' ? [-7, -3, -1, ...depois] : depois;
}
/** Onde entra mais um passo: depois do último, num tempo que ainda não existe. */
export function maisUm(g: Pronta, l: Passo[]): Passo {
  const ultimo = emOrdem(l).at(-1);
  const novo: Passo = { fazer: g.de_casa ? 'tarefa' : 'mensagem', ...(g.de_casa && { para: 'recepcao' as const }) };
  const cheio = new Set(l.map(ordemDo));
  const acha = (c: Passo[]): Passo | undefined => c.find((p) => !cheio.has(ordemDo(p)) && (!ultimo || ordemDo(p) > ordemDo(ultimo))) ?? c.find((p) => !cheio.has(ordemDo(p)));
  const hora = ultimo?.hora ?? 600;
  const dias = diasPara(g.lado).map((d) => ({ ...novo, dias: d, hora }));
  const min = g.escolhas.min.map((x) => ({ ...novo, min: x.min }));
  // Quem fala em dias continua em dias. Antes da consulta, o que falta costuma ser a hora.
  const [um, outro] = ultimo?.min === undefined && g.lado !== 'antes' ? [dias, min] : [min, dias];
  return acha(emOrdem(um)) ?? acha(emOrdem(outro)) ?? { ...novo, dias: 1, hora: 660 };
}
/** Só o que o servidor aceita: o texto da casa não volta para ele. */
export const limpa = (l: Passo[]): Passo[] => l.map(({ n, dias, hora, min, fazer, para, texto }) => ({ ...(n !== undefined && { n }), ...(min === undefined ? { dias: dias ?? 0, hora: hora ?? 600 } : { min }), fazer, ...(fazer === 'tarefa' && { para: para ?? 'recepcao' }), ...(texto && { texto }) }));

/** Altura de uma hora no desenho, de 0 no alto a 1 no pé. A noite, em que ninguém recebe nada, fica espremida. */
export function altura(min: number, f: Freios): number {
  const N = 0.13;
  if (min < f.de) return (N * min) / f.de;
  if (min >= f.ate) return 1 - N + (N * (min - f.ate)) / (1440 - f.ate);
  return N + ((1 - 2 * N) * (min - f.de)) / (f.ate - f.de);
}
export function diasEntre(de: Dia, ate: Dia): Dia[] {
  const l: Dia[] = [];
  for (let d = de; d <= ate && l.length < 100; d = somaDias(d, 1)) l.push(d);
  return l;
}
/** A frase cortada nos pedaços que a Silvea entendeu, para a tela acender cada um. */
export function pedacos(texto: string, trechos: Trecho[]): { t: string; o_que?: Trecho['o_que'] }[] {
  const letras = [...texto];
  const l: { t: string; o_que?: Trecho['o_que'] }[] = [];
  let i = 0;
  for (const x of [...trechos].sort((a, b) => a.de - b.de)) {
    if (x.de < i || x.ate > letras.length) continue;
    if (x.de > i) l.push({ t: letras.slice(i, x.de).join('') });
    l.push({ t: letras.slice(x.de, x.ate).join(''), o_que: x.o_que });
    i = x.ate;
  }
  if (i < letras.length) l.push({ t: letras.slice(i).join('') });
  return l;
}
/** O texto do passo como gente lê: o que a Silvea preenche vira palavra, e o que só vale para animal some. */
export function lacunas(texto: string, sabe: Record<string, string>): { t: string; vazio?: boolean }[] {
  const l: { t: string; vazio?: boolean }[] = [];
  for (const x of texto.split(/(\{[a-z]+\})/)) {
    const k = /^\{([a-z]+)\}$/.exec(x)?.[1];
    if (k && ['de', 'para', 'animal'].includes(k)) continue;
    if (k && !sabe[k]) l.push({ t: k === 'clinica' ? 'clínica' : k, vazio: true });
    else if (x) l.push({ t: k ? sabe[k]! : x });
  }
  return l;
}
export function resumoDaProva(p: Prova, dono: string, donos: string): string {
  if (!p.mensagens && !p.tarefas) return p.segurou ? `Nos últimos ${p.dias} dias, os freios teriam segurado tudo.` : `Nos últimos ${p.dias} dias, ninguém cairia nesta rotina.`;
  const l = [p.mensagens && `${conta(p.mensagens, 'mensagem', 'mensagens')} para ${conta(p.pessoas, dono, donos)}`, p.tarefas && `${conta(p.tarefas, 'tarefa', 'tarefas')} para a equipe`].filter(Boolean);
  return `Nos últimos ${p.dias} dias, seriam ${l.join(' e ')}.`;
}
export function dizExagero(e: Prova['exageros'][number]): string {
  const em = e.em_dias <= 1 ? 'no mesmo dia' : `em ${e.em_dias} dias`;
  if (e.recebe >= e.seriam) return `${e.nome ?? 'Uma pessoa'} já recebeu muito de outro lado: seriam ${e.seriam} mensagens ${em}.`;
  const com = e.recebe ? `recebe ${e.recebe}` : 'não recebe nenhuma';
  return `${e.nome ?? 'Uma pessoa'} teria recebido ${e.seriam} mensagens ${em}. Com os freios, ${com}.`;
}
