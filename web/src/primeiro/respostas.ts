/** As três respostas que montam o primeiro dia. As mesmas na abertura, na espera do pagamento e no Primeiro dia. */
export type Com = 'sozinho' | 'secretaria' | 'equipe';
export type Recebe = 'particular' | 'convenio' | 'os_dois';
export type Vem = 'agora' | 'sistema';
export interface Respostas { com: Com | null; recebe: Recebe | null; vem: Vem | null }
export type Qual = keyof Respostas;

export interface Opcao { v: string; t: string; sub: string }
export interface Pergunta { q: Qual; t: string; /** O que aparece na frase antes da resposta. */ vazio: string; opcoes: Opcao[] }
export const PERGUNTAS: Pergunta[] = [
  {
    q: 'com', t: 'Quem trabalha com você?', vazio: 'quem trabalha',
    opcoes: [
      { v: 'sozinho', t: 'Só eu', sub: 'Agenda, consulta e dinheiro na mesma mão.' },
      { v: 'secretaria', t: 'Eu e uma secretária', sub: 'Ela marca e recebe com a senha dela, sem abrir prontuário. Por isso conta como equipe.' },
      { v: 'equipe', t: 'Uma equipe', sub: 'Mais gente atende, e cada um tem a própria agenda.' },
    ],
  },
  {
    q: 'recebe', t: 'Quem paga a consulta?', vazio: 'quem paga',
    opcoes: [
      { v: 'particular', t: 'Particular', sub: 'Convênio nem aparece no começo.' },
      { v: 'convenio', t: 'Convênio', sub: 'Os seus convênios entram no primeiro dia.' },
      { v: 'os_dois', t: 'Os dois', sub: 'Na hora de marcar, você diz quem paga.' },
    ],
  },
  {
    q: 'vem', t: 'De onde você vem?', vazio: 'de onde vem',
    opcoes: [
      { v: 'agora', t: 'Estou começando agora', sub: 'A agenda abre vazia, pronta para o primeiro.' },
      { v: 'sistema', t: 'Já uso outro sistema', sub: 'O primeiro passo é trazer os seus pacientes. Planilha serve.' },
    ],
  },
];

/** A resposta dita no meio da frase. Com mais gente, a frase inteira passa para nós. */
export function dita(q: Qual, r: Respostas): string {
  const nos = r.com !== null && r.com !== 'sozinho';
  if (q === 'com') return r.com === 'sozinho' ? 'trabalho só eu' : r.com === 'secretaria' ? 'trabalhamos eu e uma secretária' : r.com ? 'trabalha uma equipe' : '';
  if (q === 'recebe') return r.recebe ? `${nos ? 'atendemos' : 'atendo'} ${{ particular: 'particular', convenio: 'por convênio', os_dois: 'particular e convênio' }[r.recebe]}` : '';
  return r.vem ? { agora: nos ? 'começamos agora' : 'começo agora', sistema: nos ? 'viemos de outro sistema' : 'venho de outro sistema' }[r.vem] : '';
}
export const completa = (r: Respostas): r is { com: Com; recebe: Recebe; vem: Vem } => Boolean(r.com && r.recebe && r.vem);
/** A primeira que falta. Nula quando as três foram respondidas. */
export const falta = (r: Respostas): Qual | null => PERGUNTAS.find((p) => !r[p.q])?.q ?? null;
/** Com quem trabalha, quem diz é a pessoa. Só o plano em que cabe uma não oferece equipe: trocar de plano é em outro lugar. */
export const opcoes = (p: Pergunta, umaSo: boolean): Opcao[] => (p.q === 'com' && umaSo ? p.opcoes.filter((o) => o.v === 'sozinho') : p.opcoes);
/** O que já se sabe sem perguntar. */
export const sabida = (r: Respostas, umaSo: boolean): Respostas => (umaSo ? { ...r, com: 'sozinho' } : r);

interface PlanoDaLista { id: string; ate: number | null; preco: number }
/** Nesta resposta, cabe todo mundo no plano. */
export const cabeNo = (p: PlanoDaLista | null, com: Com | null): boolean => !p || !com || com === 'sozinho' || p.ate !== 1;
/** O plano para esta resposta. O que a pessoa escolheu fica, se couber; o que veio sozinho é o menor que serve. */
export function planoPara<P extends PlanoDaLista>(planos: P[], com: Com, atual: P | null, escolhido: boolean): P | null {
  if (escolhido && cabeNo(atual, com)) return atual;
  return planos.filter((p) => cabeNo(p, com)).sort((a, b) => (a.ate ?? 1e9) - (b.ate ?? 1e9) || a.preco - b.preco)[0] ?? atual;
}
