import type { Contexto } from '../faz/entende';
import { plano, Riscada } from '../faz/frase';
import { quandoDito } from '../faz/quando';
import type { Dia, Id } from '../nucleo/tipos';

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

export interface MudaTodos { de: Dia | null; para: Dia | null; prof: Id | null; turno: { de: number; ate: number } | null; /** O nome dito que não é de ninguém que atende aqui. */ qual: string }
const DIA_DITO = '(?:hoje|amanha|depois de amanha|segunda|terca|quarta|quinta|sexta|sabado|domingo|(?:a )?semana|dia \\d|\\d{1,2}\\/)';
/** "Remarca todos do Davi de amanhã para segunda": a agenda de um dia inteira para outro. Nulo se não é isto. */
export function mudaTodos(frase: string, c: Contexto): MudaTodos | null {
  const t = plano(frase).replace(/[?!.]+\s*$/, '');
  if (!/^(?:(?:pode|quero|preciso|por favor|agora|ja) )*(?:remarc|reagend|mud|pass|transf|jog|adi|antecip|empurr)[a-z]* /.test(t) || !/\b(?:tod[oa]s|todo mundo|tudo|(?:os|as) pacientes|os horarios|as consultas|(?:a )?agenda(?: toda| inteira)?)\b/.test(t)) return null;
  const corte = new RegExp(`^(.*) (?:para|pra|pro) (?:a |o )?(?=${DIA_DITO})`).exec(t);
  const antes = new Riscada(corte ? frase.slice(0, corte[1]!.length) : frase), q = quandoDito(antes, c.hoje, c.minuto);
  const depois = corte && quandoDito(new Riscada(frase.slice(corte[0].length)), c.hoje, c.minuto);
  // Uma hora no meio é de um horário só, e uma semana inteira não cabe numa lista que se confere.
  if (q.hora || depois?.hora) return null;
  const dele = c.profissionais.filter((x) => plano(x.nome).split(' ').some((n) => n.length > 2 && !/^dra?\.?$/.test(n) && new RegExp(`\\b${n}\\b`).test(antes.resta)));
  const um = /\b(?:d[ao]|com (?:a |o )?) ?(?:(?:dra?|enf|doutora?)\.? )?([a-z]{3,})/.exec(antes.resta.replace(/\b(?:tod[oa]s|todo mundo|tudo|os|as|pacientes|horarios|consultas|agenda|toda|inteira|dia)\b/g, ' ').replace(/\s+/g, ' '));
  const meu = !dele.length && !um && c.eu.profissional_id;
  return { de: q.ate ? null : (q.dia?.v ?? null), para: depois?.ate ? null : (depois?.dia?.v ?? null), prof: dele.length === 1 ? dele[0]!.id : meu || null, turno: q.turno?.v ?? null, qual: dele.length > 1 ? dele[0]!.nome : !dele.length && um ? um[1]! : '' };
}
