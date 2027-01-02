import { limpa } from './fala';

/**
 * A conversa continua de onde parou. Estas regras só valem para a frase curta que fala do que está logo acima:
 * "pode", "desfaz", "manda o comprovante", "e amanhã?". O resto segue o caminho de um pedido novo.
 */
export type Segue = 'faz' | 'deixa' | 'desfaz' | 'comprovante' | 'desmarca';
const FALA: [Segue, RegExp][] = [
  ['desfaz', /^(?:(?:nao|ops|opa|errei|calma)[, ]+)?(?:desfaz\w*|desfaca|volta atras|volte atras|desfazer)(?: (?:isso|esse|essa|o ultimo|tudo isso))?(?: por favor)?$/],
  ['comprovante', /^(?:e |agora )?(?:(?:me )?(?:mand[ae]r?|emit[ae]|emitir|gera\w*|gere|imprim\w+|mostr\w+|abr[ae]|abrir|faz|quero|ver|cade) )?(?:o |a |um |uma )?(?:comprovante|papel do horario)(?: (?:dela|dele|disso|do horario|de agendamento|para (?:ela|ele)|por favor))*$/],
  ['desmarca', /^(?:(?:nao|entao)[, ]+)?(?:desmarc\w+|desmarque|cancel[ae]r?)(?: (?:ela|ele|isso|esse|essa|esse horario|o horario|a consulta|a sessao))?(?: por favor)?$/],
  ['faz', /^(?:sim|isso(?: mesmo)?|pode(?: sim| fazer| marcar| mandar| ser| confirmar)?|faz|faca|manda(?: ver)?|confirm[ao]|confirma(?:do)?|ok|certo|beleza|blz|vai|fechado|perfeito|esta certo|ta certo|marca|pode sim)(?:[, ]+(?:pode|faz|marcar?|por favor|obrigad[ao]|isso|sim))*$/],
  ['deixa', /^(?:nao(?: precisa| quero(?: mais)?| faz)?|deixa(?: (?:para la|pra la|quieto|isso))?|esquece(?: isso)?|para|cancela isso|nada|agora nao|depois(?: vejo)?)$/],
];
/** `mesa`: há um pedido esperando. `horario`: o último que foi feito tem um horário. Sem nenhum, a frase curta não fala de nada. */
export function segue(frase: string, tem: { mesa: boolean; feito: boolean; horario: boolean }): Segue | null {
  const t = limpa(frase);
  const s = FALA.find(([, r]) => r.test(t))?.[0];
  if (!s) return null;
  if (s === 'faz' || s === 'deixa') return tem.mesa ? s : null;
  if (s === 'desfaz') return tem.feito ? s : null;
  // Com um pedido na mesa, "cancela" é deixar o pedido, e não mexer no que já foi marcado.
  if (s === 'desmarca') return tem.mesa ? 'deixa' : tem.horario ? s : null;
  return tem.horario ? s : null;
}

const DIA = /\b(?:de |em |d[ao] |n[ao] |para |pra |ate )?(?:depois de amanha|anteontem|ontem|hoje|amanha|agora|(?:ess[ea] |est[ea] |proxim[ao] )?(?:semana|mes)(?: passad[ao]| anterior| que vem)?|(?:segunda|terca|quarta|quinta|sexta|sabado|domingo)(?:-feira)?|(?:dia )?\d{1,2}\/\d{1,2}|janeiro|fevereiro|marco|abril|maio|junho|julho|agosto|setembro|outubro|novembro|dezembro)\b/g;
const QUEM = /\b(?:d[ao]|com(?: [ao])?|de) (?:(?:dra?|enf)\.? )?(?!(?:semana|mes|dia|manha|tarde|noite|estoque|caixa|agenda|clinica)\b)[a-z]{3,}\b/g;
/** "E amanhã?", "e da Marina?": a mesma pergunta de antes, com o que mudou no lugar. */
export function mesmaPergunta(antes: string, frase: string): string | null {
  const t = limpa(frase);
  const m = /^e (.{2,40})$/.exec(t);
  if (!m || /\b(?:marc|manda|faz|avis|receb|pag)/.test(m[1]!)) return null;
  const resto = m[1]!.replace(/^(?:a|o|as|os) (?=\w+$)/, (x) => (new RegExp(DIA.source).test(m[1]!) ? '' : `d${x.trim()[0]} `));
  const a = limpa(antes), temDia = new RegExp(DIA.source).test(resto);
  const base = (temDia ? a.replace(new RegExp(DIA.source, 'g'), ' ') : a.replace(new RegExp(QUEM.source, 'g'), ' ')).replace(/\s+/g, ' ').trim();
  return base ? `${base} ${resto}?` : null;
}
