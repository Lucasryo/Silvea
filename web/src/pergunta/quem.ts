import { le } from '../nucleo/api';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { alta, diaCheio } from '../nucleo/tempo';
import { semAcento } from '../nucleo/texto';
import type { Id, Lista, PacienteCurto } from '../nucleo/tipos';
import type { Resposta } from './responde';

export interface Quem { id: Id; nome: string }
/** De quem a conversa vem falando. `apontado` é quem a pessoa escolheu com o arroba: vale sobre o que o nome acharia. */
export interface DeQuem extends Quem { apontado?: boolean }

const nomeDe = (p: PacienteCurto): string => p.nome_social ?? p.nome;
/** Um só: é ele. Vários ou ninguém: a resposta é a pergunta de volta, e nunca um palpite. */
export async function quemE(dito: string, de: DeQuem | null): Promise<Quem | Resposta | null> {
  // Sai sem a marca de apontado: ela vale só para a frase em que a pessoa apontou.
  if (de && (de.apontado || !dito)) return { id: de.id, nome: de.nome };
  if (!dito) {
    const a = await (await import('../faz/mundo')).quemAberto();
    return a && { id: a.id, nome: a.nome };
  }
  const { itens } = await le<Lista<PacienteCurto>>(`/pacientes?busca=${encodeURIComponent(dito)}`);
  const igual = itens.filter((x) => semAcento(nomeDe(x)) === dito || semAcento(x.nome) === dito);
  const um = itens.length === 1 ? itens[0] : igual.length === 1 ? igual[0] : itens.find((x) => x.id === de?.id);
  if (um) return { id: um.id, nome: nomeDe(um) };
  const chama = alta(dito);
  if (!itens.length) return { frase: `Não achei ${chama} no cadastro.`, sub: 'Confira o nome, ou aponte a pessoa com @.', linhas: [], mais: 0, fonte: 'Pacientes' };
  return {
    frase: `Qual ${chama}?`, sub: 'Toque em quem é, e eu respondo.', mais: Math.max(0, itens.length - 5), fonte: 'Pacientes', abre: () => rota.vai('/pacientes'),
    linhas: itens.slice(0, 5).map((x) => ({ id: x.id, nome: nomeDe(x), sub: x.nascimento ? `nasceu em ${diaCheio(x.nascimento)}` : '', quem: { id: x.id, nome: nomeDe(x) }, vai: () => rota.vai(`/pacientes/${x.id}`) })),
  };
}
export const achou = (x: Quem | Resposta | null): x is Quem => Boolean(x && 'nome' in x);
/** Ninguém dito e ninguém na tela. */
export const deQuem = (): Resposta => ({ frase: 'De quem você fala?', sub: `Escreva o nome, ou aponte a pessoa com @.${sessao.pode('VerFichaPaciente') ? '' : ' O seu acesso não abre fichas.'}`, linhas: [], mais: 0, fonte: 'Pacientes' });
