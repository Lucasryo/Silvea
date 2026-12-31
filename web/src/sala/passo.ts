import type { Compromisso } from '../nucleo/tipos';

/** Quem tocou em Atender sem querer, com a pessoa ainda sentada na sala, percebe logo: por este tempo o botão de chamar continua na lista. */
const ENGANO = 10 * 60_000;

/** Quem pode ser chamado: quem chegou, e quem já entrou enquanto pode ter sido engano. A janela do horário oferece sempre. */
export function daParaChamar(c: Pick<Compromisso, 'situacao' | 'comecou_em'>, ja: boolean, agora: number, sempre = false): boolean {
  if (c.situacao === 'chegou') return true;
  return c.situacao === 'atendimento' && (ja || sempre || Boolean(c.comecou_em && agora - Date.parse(c.comecou_em) < ENGANO));
}

/** Quem trabalha só e não tem televisão não tem a quem avisar: Atender já diz ao celular da pessoa que é a vez dela. A janela do horário continua oferecendo. */
export const temQuemVeja = (m: { sozinho: boolean; televisao: boolean; ja: boolean }, sempre = false): boolean => sempre || m.ja || m.televisao || !m.sozinho;

/** O botão da recepção ao lado de quem espera. Chamar é pôr o nome na televisão; sem televisão, ou já chamado, o que falta dizer é que a pessoa entrou. */
export const passoDaEspera = (m: { televisao: boolean; ja: boolean; chama: boolean }): 'chama' | 'entra' => (m.chama && m.televisao && !m.ja ? 'chama' : 'entra');
