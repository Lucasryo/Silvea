/** O caixa para a frente. O servidor diz o que vem; aqui se simula sem gravar nada, em centavos inteiros. */
import { reais } from '../nucleo/dinheiro';
import { diaDaSemana, diaLongo, somaDias } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Id } from '../nucleo/tipos';

export type FonteDe = 'caixa' | 'repete' | 'costuma' | 'maquininha';
export interface Item { id: Id | null; versao: number | null; dia: Dia; era: Dia | null; valor: Centavos; nome: string; categoria: string; fonte: FonteDe; porque: string | null }
export interface Saldo { valor: Centavos; base: Centavos; dia: Dia; fonte: 'extrato' | 'pessoa'; desde: Centavos; velho: boolean; contas: { nome: string; valor: Centavos; dia: Dia }[] }
export interface Deve { nome: string; quantas: number; soma: Centavos; desde: Dia }
export interface Falta { dia: Dia; fica: Centavos; fundo_em: Dia; fundo: Centavos; volta: Dia | null }
export interface Frente {
  hoje: Dia;
  ate: Dia;
  saldo: Saldo | null;
  falta: Falta | null;
  falta_certa: Falta | null;
  itens: Item[];
  costume: { semanas: number; fonte: 'extrato' | 'caixa'; entra: Centavos[]; sai: Centavos[] } | null;
  devem: { quantas: number; soma: Centavos; quem: Deve[] };
  esquecidas: { quantas: number; soma: Centavos };
  cartao_sem_dia: Centavos;
}

/** O que a pessoa está experimentando: a conta que muda de dia, por posição, e quem deve e pagaria até um dia. */
export interface Ensaio { muda: Record<number, Dia>; paga: Record<string, Dia> }
export const NADA: Ensaio = { muda: {}, paga: {} };
export const vazio = (e: Ensaio): boolean => !Object.keys(e.muda).length && !Object.keys(e.paga).length;

export const diasDe = (hoje: Dia, ate: Dia): number => Math.round((Date.parse(`${ate}T12:00:00Z`) - Date.parse(`${hoje}T12:00:00Z`)) / 86_400_000) + 1;
export const casa = (dia: Dia, hoje: Dia): number => Math.max(0, diasDe(hoje, dia) - 1);
export const diaDoItem = (f: Frente, i: number, e: Ensaio): Dia => e.muda[i] ?? f.itens[i]!.dia;

/** Como cada dia termina, de hoje até o fim. */
export function linha(f: Frente, costume: boolean, e: Ensaio = NADA): Centavos[] {
  const n = diasDe(f.hoje, f.ate);
  const anda = Array<Centavos>(n).fill(0);
  const poe = (dia: Dia, v: Centavos): void => {
    const x = casa(dia, f.hoje);
    if (x < n) anda[x]! += v;
  };
  f.itens.forEach((it, i) => poe(e.muda[i] ?? it.dia, it.valor));
  for (const d of f.devem.quem) if (e.paga[d.nome]) poe(e.paga[d.nome]!, d.soma);
  if (costume && f.costume) for (let i = 0; i < n; i++) anda[i]! += (f.costume.entra[i] ?? 0) - (f.costume.sai[i] ?? 0);
  let fica = f.saldo?.valor ?? 0;
  return anda.map((v) => (fica += v));
}

/** O primeiro dia que termina no vermelho, o pior dele e quando volta a sobrar. A mesma conta do servidor. */
export function falta(v: Centavos[], hoje: Dia): Falta | null {
  const a = v.findIndex((x) => x < 0);
  if (a < 0) return null;
  const b = v.findIndex((x, i) => i > a && x >= 0);
  const trecho = v.slice(a, b < 0 ? undefined : b);
  const fundo = Math.min(...trecho);
  return { dia: somaDias(hoje, a), fica: v[a]!, fundo_em: somaDias(hoje, a + trecho.indexOf(fundo)), fundo, volta: b < 0 ? null : somaDias(hoje, b) };
}

/** Salário, imposto e repasse não se empurram: a tela não sugere, mas a pessoa pode experimentar. */
const NAO_ADIA = /^(equipe|impostos?|repasses?|emprestimos|devolucoes)$/;
/** Domingo e sábado não são dia de combinar pagamento. */
const util = (d: Dia): Dia => (diaDaSemana(d) === 6 ? somaDias(d, 2) : diaDaSemana(d) === 0 ? somaDias(d, 1) : d);

export interface Saida { chave: string; tipo: 'adia' | 'recebe' | 'todos'; i?: number; nome: string; valor: Centavos; para: Dia; /** Como fica a falta só com isto. */ depois: Falta | null }
/** O que, sozinho, tira a falta ou a empurra para mais longe. Primeiro o que resolve, depois o que mais ajuda. */
export function saidas(f: Frente, costume: boolean, e: Ensaio = NADA): Saida[] {
  if (!f.saldo) return [];
  const agora = falta(linha(f, costume, e), f.hoje);
  if (!agora) return [];
  const r: Saida[] = [];
  // Tapar menos de um quarto do buraco não é saída, é distração.
  const melhor = (d: Falta | null): boolean => !d || d.dia > agora.dia || (d.dia === agora.dia && (d.fundo - agora.fundo) * 4 >= -agora.fundo);
  f.itens.forEach((it, i) => {
    const dia = diaDoItem(f, i, e);
    if (it.valor >= 0 || e.muda[i] || dia > agora.fundo_em || NAO_ADIA.test(it.categoria)) return;
    // O menor adiamento que resolve, até trinta dias; se nenhum resolve, o que mais ajuda.
    let achou: Saida | null = null;
    for (let n = 1; n <= 30; n++) {
      const para = util(somaDias(dia, n));
      if (para > f.ate) break;
      const depois = falta(linha(f, costume, { ...e, muda: { ...e.muda, [i]: para } }), f.hoje);
      if (melhor(depois) && (!achou || !depois || (achou.depois && depois.dia > achou.depois.dia))) achou = { chave: `a${i}`, tipo: 'adia', i, nome: it.nome, valor: -it.valor, para, depois };
      if (!depois) break;
    }
    if (achou) r.push(achou);
  });
  const antes = agora.dia > f.hoje ? somaDias(agora.dia, -1) : f.hoje;
  for (const d of f.devem.quem) {
    if (e.paga[d.nome]) continue;
    const depois = falta(linha(f, costume, { ...e, paga: { ...e.paga, [d.nome]: antes } }), f.hoje);
    if (melhor(depois)) r.push({ chave: `p${d.nome}`, tipo: 'recebe', nome: d.nome, valor: d.soma, para: antes, depois });
  }
  // Muita gente devendo pouco: ninguém resolve sozinho, e todos juntos sim.
  const todos = f.devem.quem.filter((d) => !e.paga[d.nome]);
  if (todos.length > 1 && !r.some((s) => s.tipo === 'recebe' && !s.depois)) {
    const depois = falta(linha(f, costume, { ...e, paga: { ...e.paga, ...Object.fromEntries(todos.map((d) => [d.nome, antes])) } }), f.hoje);
    if (melhor(depois)) r.push({ chave: 'todos', tipo: 'todos', nome: '', valor: todos.reduce((t, d) => t + d.soma, 0), para: antes, depois });
  }
  const nota = (s: Saida): string => (s.depois ? s.depois.dia : '9');
  // Entre as que resolvem, a que mexe menos: primeiro receber o que já é da clínica, depois o menor adiamento.
  return r.sort((a, b) => nota(b).localeCompare(nota(a)) || Number(a.tipo === 'adia') - Number(b.tipo === 'adia') || (a.para < b.para ? -1 : a.para > b.para ? 1 : 0) || (b.depois?.fundo ?? 0) - (a.depois?.fundo ?? 0));
}

const semSemana = (d: Dia): string => diaLongo(d).replace(/^[^,]+, /, '');
export const emDia = (d: Dia, hoje: Dia): string => (d === hoje ? 'hoje' : d === somaDias(hoje, 1) ? 'amanhã' : `em ${semSemana(d)}`);
export const ateDia = (d: Dia, hoje: Dia): string => (d === hoje ? 'hoje' : `até ${semSemana(d)}`);
export const paraDia = (d: Dia, hoje: Dia): string => (d === hoje ? 'hoje' : d === somaDias(hoje, 1) ? 'amanhã' : semSemana(d));

export function manchete(f: Frente, x: Falta | null): string {
  if (!f.saldo) return 'Falta saber quanto há nas contas';
  return x ? `Falta dinheiro ${emDia(x.dia, f.hoje)}` : 'Não falta dinheiro nos próximos 90 dias';
}
export function apoio(f: Frente, v: Centavos[], x: Falta | null): string {
  if (!f.saldo) return 'Com o saldo, a linha dos próximos 90 dias aparece aqui.';
  if (!x) {
    const menor = Math.min(...v);
    return `O dia mais apertado termina com ${reais(menor)}, ${emDia(somaDias(f.hoje, v.indexOf(menor)), f.hoje)}.`;
  }
  const quanto = x.fundo === x.fica ? `Faltam ${reais(-x.fica)}` : `Faltam ${reais(-x.fica)}, e chega a ${reais(-x.fundo)} ${emDia(x.fundo_em, f.hoje)}`;
  // Voltar a sobrar por uns dias não é resolver: se falta de novo adiante, diz.
  const outra = x.volta ? falta(v.slice(casa(x.volta, f.hoje)), x.volta) : null;
  return `${quanto}. ${x.volta ? `Volta a sobrar ${emDia(x.volta, f.hoje)}${outra ? ` e falta de novo ${emDia(outra.dia, f.hoje)}, até ${reais(-outra.fundo)}` : ''}.` : 'Não volta a sobrar até onde se vê.'}`;
}
/** `era` é a falta de antes: no mesmo dia, a ideia só diminui o buraco, e a frase não pode parecer que resolveu. */
export const comoFica = (s: Saida, hoje: Dia, era: Falta | null = null): string =>
  !s.depois ? 'Não falta mais' : era && s.depois.dia <= era.dia ? `Ainda faltam ${reais(-s.depois.fundo)}` : `Só falta ${emDia(s.depois.dia, hoje)}`;
export const DE_ONDE: Record<FonteDe, string> = { caixa: 'No caixa', repete: 'Volta todo mês', costuma: 'Pelo costume', maquininha: 'Maquininha' };

export interface NoDia { dia: Dia; itens: { it: Item; i: number }[]; fica: Centavos }
/** Os dias em que algo acontece, com o que muda e como o dia termina. */
export function porDia(f: Frente, v: Centavos[], e: Ensaio = NADA): NoDia[] {
  const m = new Map<Dia, NoDia>();
  f.itens.forEach((it, i) => {
    const dia = diaDoItem(f, i, e);
    const n = m.get(dia) ?? { dia, itens: [], fica: v[casa(dia, f.hoje)] ?? 0 };
    n.itens.push({ it, i });
    m.set(dia, n);
  });
  return [...m.values()].sort((a, b) => (a.dia < b.dia ? -1 : 1));
}
/** De onde vem o costume, numa frase. */
export function oCostume(f: Frente): string {
  const c = f.costume;
  if (!c) return 'Com quatro semanas de extrato ou de caixa, a linha passa a contar também o que costuma entrar e sair.';
  const soma = (x: Centavos[]): Centavos => x.reduce((t, y) => t + y, 0);
  return `Previsão: além do que já tem data, o que costuma entrar, ${reais(soma(c.entra))}, e sair, ${reais(soma(c.sai))}, até o fim. É a média das últimas ${plural(c.semanas, 'semana', 'semanas')} ${c.fonte === 'extrato' ? 'do extrato' : 'do caixa'}, sem contar duas vezes o que já está combinado.`;
}
