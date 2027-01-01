import { horaDe } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';
import type { Instante } from '../nucleo/tipos';

export interface Escolha { id: string; nome: string; diz: string; do_lugar: boolean }
/** O que vale agora, o que dá para escolher e o que já está marcado para frente. */
export interface Fuso { fuso: string; escolhas: Escolha[]; marcados: number; primeiro: Instante | null }

/** O efeito dito antes de trocar: o relógio, o que está marcado e o que já passou. */
export function efeito(f: Fuso, para: string, agora: number): string[] {
  const l = [`O relógio da clínica passa de ${horaDe(agora, f.fuso)} para ${horaDe(agora, para)}.`];
  if (f.marcados) l.push(`${plural(f.marcados, 'horário marcado continua', 'horários marcados continuam')} na mesma hora do relógio${f.primeiro ? `: o próximo, das ${horaDe(f.primeiro, f.fuso)}, segue às ${horaDe(f.primeiro, f.fuso)}` : ''}. Ninguém recebe aviso.`);
  else l.push('Não há nada marcado para frente.');
  l.push('O que já passou não muda.');
  return l;
}
