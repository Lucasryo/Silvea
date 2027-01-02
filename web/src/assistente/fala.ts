import type { Contexto } from '../faz/entende';
import { plano, Riscada } from '../faz/frase';
import { quandoDito } from '../faz/quando';
import type { Dia } from '../nucleo/tipos';

/** A frase sem acento, sem pontuação no fim e com um espaço só. */
export const limpa = (t: string): string => plano(t).replace(/[?!.,;]+/g, (x, i: number, s: string) => (i + x.length >= s.trimEnd().length ? '' : x)).replace(/\s+/g, ' ').trim();
/** "Obrigada", "bom dia": gente fala assim, e merece resposta curta em vez de "não entendi". */
export function cortesia(frase: string): string | null {
  const t = limpa(frase);
  if (/^(?:(?:muito )?obrigad[ao]|valeu|brigad[ao]|show|otimo|perfeito|legal|maravilha)(?: \w+)?$/.test(t)) return 'Estou aqui quando precisar.';
  if (/^(?:oi|ola|bom dia|boa tarde|boa noite|opa|e ai|tudo bem)(?:[, ]+(?:silvea|tudo bem|bom dia|boa tarde|boa noite))*$/.test(t)) return 'Diga o que precisa, do jeito que falaria com alguém da equipe.';
  return null;
}

/** "Manda confirmação para todo mundo de amanhã": um pedido, muita gente. Devolve o dia, ou nulo se não é isto. */
export function paraTodos(frase: string, c: Contexto): Dia | null {
  const r = new Riscada(frase);
  if (!/^(?:(?:pode|quero|por favor|agora|ja) )*(?:mand\w+|envi\w+|deix\w+|prepar\w+|confirm\w+|lembr\w+|avis\w+|ped(?:e|ir) (?:para|pra) confirmar)\b/.test(r.liso)) return null;
  if (!/\bconfirm\w*|\blembr\w*/.test(r.liso) || !/\b(?:todo mundo|todos|todas|quem|o pessoal|os pacientes|as pacientes|os tutores|os clientes|os horarios|a agenda|geral)\b/.test(r.liso)) return null;
  const q = quandoDito(r, c.hoje, c.minuto);
  if (q.ate) return null;
  return q.dia?.v ?? '';
}
