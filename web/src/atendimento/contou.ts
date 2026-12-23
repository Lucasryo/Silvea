import type { Contada, RespostasDele } from '../nucleo/tipos';

/** O que a pessoa respondeu à profissão, em frase de prontuário. Só troca a pergunta por palavras: não conclui nada. */
/** O que a pessoa escreveu fica como ela escreveu: só a opção pronta perde a letra grande no meio da frase. */
const min = (c: Contada): string => (c.valor === c.resposta ? c.resposta : c.resposta[0]!.toLowerCase() + c.resposta.slice(1));
/** Um item só não leva plural. */
const conta = (c: Contada): string => (c.valor === 1 ? c.resposta.replace(/s$/, '') : c.resposta);
const de = (nao: string, resto: Record<string, string>) => (c: Contada): string => resto[String(c.valor)] ?? `${nao}: ${min(c)}`;
const FRASE: Record<string, (c: Contada) => string> = {
  desde: (c) => (c.valor === 'hoje' ? 'Começou hoje' : `Começou ${min(c)}`),
  // Nutrição
  objetivo: (c) => `Objetivo: ${min(c)}`,
  refeicoes: (c) => `Num dia comum, come: ${min(c)}`,
  intestino: (c) => `Intestino: ${min(c)}`,
  agua: (c) => `Bebe ${conta(c)} de água por dia`,
  sono: (c) => `Dorme ${conta(c)} por noite`,
  treino: (c) => `Treino: ${min(c)}`,
  restricao: (c) => `Restrição, intolerância ou dieta: ${min(c)}`,
  nao_come: (c) => `Não come: ${min(c)}`,
  // Veterinária
  come: (c) => (c.valor === 'nao_sei' ? 'O tutor não reparou como está comendo' : `Come ${min(c)}`),
  bebe: (c) => (c.valor === 'nao_sei' ? 'Não reparou como está bebendo água' : `Bebe água: ${min(c)}`),
  fezes: (c) => (c.valor === 'nao_sei' ? 'Não reparou nas fezes' : c.valor === 'nao_fez' ? 'Não está fazendo fezes' : `Fezes: ${min(c)}`),
  vomito: de('Vômito', { nao: 'Não vomitou', uma: 'Vomitou uma vez', varias: 'Vomitou várias vezes', nao_sei: 'Não reparou se vomitou' }),
  onde_vive: (c) => `Vive ${min(c)}`,
  outros_animais: (c) => `Outros animais em casa: ${min(c)}`,
  peso: (c) => `Peso dito pelo tutor: ${c.resposta}`,
  // Psicologia e estética: a mesma pergunta, uma de sim ou não e outra escrita
  ja_fez: (c) => (c.valor === true ? 'Já fez terapia antes' : c.valor === false ? 'Nunca fez terapia' : `Já fez: ${min(c)}`),
  mora_com: (c) => `Com quem mora: ${min(c)}`,
  // Fisioterapia, fonoaudiologia e terapia ocupacional
  dor: (c) => `Dor ${c.resposta} quando respondeu`,
  nao_consegue: (c) => `O que não consegue fazer: ${min(c)}`,
  // Estética
  gestacao: de('Gestação', { nao: 'Diz que não está grávida nem amamentando', gestante: 'Está grávida', pode_ser: 'Pode estar grávida', amamentando: 'Está amamentando' }),
  medicamentos: (c) => `Usa: ${min(c)}`,
  // Podologia
  diabetes: de('Diabetes', { nao: 'Diz que não tem diabetes', sim: 'Diz que tem diabetes', nao_sei: 'Não sabe se tem diabetes' }),
  sensibilidade: de('Pés', { bem: 'Sente bem os pés', formiga: 'Os pés formigam ou ficam dormentes', pouco: 'Quase não sente os pés' }),
  calcado: (c) => (c.valor === 'outro' ? 'Usa mais outro tipo de calçado' : `Usa mais ${min(c)}`),
};
/** As que valem pelo motivo já dizem tudo: vão como a pessoa escreveu. */
const CRUAS = ['notou', 'trouxe', 'onde', 'incomoda'];
/** Quem chamar numa emergência é cadastro, não é história: aparece na lista e não vai para o texto. */
export const ehContato = (c: Pick<Contada, 'id'>): boolean => c.id === 'emergencia';

function limpa(t: string): string {
  // Cada linha que a pessoa escreveu vira uma frase.
  const x = t.trim().replace(/[\s.;,]*\n+\s*/g, '. ').replace(/[\s.;,]+$/, '').replace(/([!?:])\. /g, '$1 ');
  return x && x[0]!.toUpperCase() + x.slice(1);
}
/** Tudo num parágrafo só, pronto para o texto da consulta. */
export function emFrase(x: Pick<RespostasDele, 'respostas' | 'perguntas'>): string {
  const l = (x.perguntas ?? []).filter((c) => !ehContato(c));
  const ditas = l.map((c) => (CRUAS.includes(c.id) ? c.resposta : (FRASE[c.id]?.(c) ?? `${c.pergunta.replace(/[?.\s]+$/, '')}: ${min(c)}`)));
  const t = [x.respostas?.motivo, x.respostas?.conta, ...ditas].filter(Boolean) as string[];
  // Sem pergunta da profissão, o texto é o de sempre.
  return l.length ? t.map((y) => limpa(y)).filter(Boolean).map((y) => (/[!?]$/.test(y) ? y : `${y}.`)).join(' ') : t.join('. ');
}
/** Por que veio, em uma linha. Sem motivo, quem responde é a primeira pergunta da profissão, que vale por ele. */
export const porQueVeio = (x: Pick<RespostasDele, 'respostas' | 'perguntas'> | null): string => x?.respostas?.motivo || x?.perguntas?.[0]?.resposta || '';
