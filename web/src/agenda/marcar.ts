import type { Id } from '../nucleo/tipos';
import { CABEM } from './servico';

/**
 * O serviço que vale agora. O que alguém escolheu, se esta pessoa faz. Sem escolha, o primeiro só vem marcado quando a
 * pessoa que atende foi tocada na agenda e faz poucos. Pelo botão de marcar ninguém disse nada ainda: a tela pergunta,
 * porque com o serviço mudam a pessoa, a sala e o preço. Clínica de um serviço só não tem o que perguntar.
 * `saida` é o que vem no lugar do primeiro: a sessão, para quem já teve a primeira conversa. Pelo botão, nem ela vem.
 */
export function servicoAgora(m: { quer: Id | undefined; dele: Id[]; clinica: number; aberto: boolean; saida?: Id | '' }): Id | '' {
  if (m.quer) return m.dele.includes(m.quer) ? m.quer : '';
  return m.dele.length > CABEM || (m.aberto && m.clinica > 1) ? '' : m.saida || (m.dele[0] ?? '');
}

/** Escolhido o serviço antes da pessoa: vai com quem faz e tem a primeira hora livre. Empate fica na ordem da clínica; sem hora no dia, o primeiro que faz. */
export function quemPrimeiro(fazem: { id: Id; livre: number | null }[]): Id | undefined {
  return fazem.reduce<{ id: Id; livre: number | null } | undefined>((a, b) => (!a || (b.livre ?? Infinity) < (a.livre ?? Infinity) ? b : a), undefined)?.id;
}
