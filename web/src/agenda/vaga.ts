import { diaCurto, diaFalado, horaDe, partes } from '../nucleo/tempo';
import { plural, primeiro } from '../nucleo/texto';
import type { Compromisso, Dia, Espera, Id, Instante, Profissional } from '../nucleo/tipos';
import { espera } from './grade';

/** Um horário que acabou de abrir porque alguém saiu dele. */
export interface Vaga { inicio: Instante; fim: Instante; profissional_id: Id; sala_id: Id | null; de: Id }
export interface Cabe { id: Id; paciente: { id: Id; nome: string }; tipo_id: Id; minutos: number; porque: string; pede: string | null; espera?: Espera; vem?: Compromisso }

const DIA = 86_400_000;
const min = (a: Instante, b: Instante): number => Math.round((Date.parse(b) - Date.parse(a)) / 60_000);

/**
 * Quem pode ficar com a vaga: primeiro quem está na lista de espera, depois quem vem só mais tarde com a mesma
 * pessoa e ganharia dias. Só soma e compara: ninguém é marcado sem dizer que sim.
 */
export function quemCabe(v: Vaga, esperam: Espera[], marcados: Compromisso[], prof: Profissional | undefined, hoje: Dia, fuso: string): Cabe[] {
  const cabe = min(v.inicio, v.fim);
  const dia = partes(v.inicio, fuso).dia;
  const dura = (t: Id): number => prof?.tipos.find((x) => x.id === t)?.duracao_min ?? Infinity;
  // Quem já vem neste dia, ou acabou de sair desta vaga, não é candidato.
  const fora = new Set(marcados.filter((c) => c.id === v.de || (c.situacao !== 'cancelado' && partes(c.inicio, fuso).dia === dia)).map((c) => c.paciente.id));
  const lista: Cabe[] = [];
  const poe = (x: Cabe): void => {
    if (fora.has(x.paciente.id)) return;
    fora.add(x.paciente.id);
    lista.push(x);
  };
  const h = partes(v.inicio, fuso).min / 60;
  // Quem pediu outra parte do dia continua na lista, mas depois de quem serve.
  const contra = (e: Espera): number => Number(/manh/i.test(e.preferencia ?? '') ? h >= 12 : /tarde/i.test(e.preferencia ?? '') ? h < 12 : /noite/i.test(e.preferencia ?? '') && h < 18);
  for (const e of [...esperam].sort((a, b) => contra(a) - contra(b) || a.criado_em.localeCompare(b.criado_em))) {
    if ((e.profissional_id && e.profissional_id !== v.profissional_id) || dura(e.tipo_id) > cabe) continue;
    poe({ id: e.id, paciente: e.paciente, tipo_id: e.tipo_id, minutos: dura(e.tipo_id), porque: `Na espera desde ${diaFalado(partes(e.criado_em, fuso).dia, hoje)}`, pede: e.preferencia, espera: e });
  }
  const depois = marcados.filter((c) => c.profissional_id === v.profissional_id && espera(c) && Date.parse(c.inicio) - Date.parse(v.inicio) >= 2 * DIA && min(c.inicio, c.fim) <= cabe);
  for (const c of depois.sort((a, b) => b.inicio.localeCompare(a.inicio))) {
    const dias = Math.round((Date.parse(`${partes(c.inicio, fuso).dia}T12:00Z`) - Date.parse(`${dia}T12:00Z`)) / DIA);
    poe({ id: c.id, paciente: c.paciente, tipo_id: c.tipo_id, minutos: min(c.inicio, c.fim), porque: `Vem em ${diaCurto(partes(c.inicio, fuso).dia)}. Adianta ${plural(dias, 'dia', 'dias')}`, pede: null, vem: c });
  }
  return lista;
}

/** O convite, pronto para a pessoa ler e mandar. */
export const convite = (nome: string, v: Vaga, curto: string, clinica: string, hoje: Dia, fuso: string): string =>
  `Oi, ${primeiro(nome)}! Aqui é da ${clinica}. Abriu um horário ${diaFalado(partes(v.inicio, fuso).dia, hoje)} às ${horaDe(v.inicio, fuso)} com ${curto}. Quer ficar com ele? Me responda aqui que eu já separo.`;

/** O pedido de confirmação, pronto para ler e mandar. O endereço confirma, desmarca, adianta as perguntas e avisa a chegada. */
export const pedido = (c: Compromisso, curto: string, clinica: string, url: string, hoje: string, fuso: string, video = false): string =>
  `Oi, ${primeiro(c.paciente.nome)}! Aqui é da ${clinica}. Você tem horário ${diaFalado(partes(c.inicio, fuso).dia, hoje)} às ${horaDe(c.inicio, fuso)}${curto ? ` com ${curto}` : ''}. ${video ? `É por vídeo, por este mesmo endereço, sem instalar nada. Você pode? Responda por aqui: ${url}` : `Você vem? Responda por aqui: ${url}`}`;
