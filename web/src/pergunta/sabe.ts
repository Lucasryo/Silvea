import { sessao } from '../nucleo/sessao.svelte';
import { entende, type Tema } from './entende';

/** O que esta pessoa pode perguntar. A resposta mora em `responde.ts` e só desce quando alguém pergunta. */
export const PEDE: Record<Tema, () => boolean> = {
  entrou: () => sessao.pode('VerFinanceiro'), saiu: () => sessao.pode('VerFinanceiro'), deve: () => sessao.pode('VerFinanceiro'),
  confirmar: () => sessao.pode('VerAgenda'), faltou: () => sessao.pode('VerAgenda'), atendidos: () => sessao.pode('VerAgenda'),
  livre: () => sessao.pode('VerAgenda'), esperando: () => sessao.pode('VerAgenda'), quem_vem: () => sessao.pode('VerAgenda'),
  acabando: () => sessao.tem('estoque'), valeu: () => sessao.pode('VerIndicadores'),
  proximo: () => sessao.pode('VerAgenda'), repasse: () => sessao.tem('repasses') && (sessao.pode('VerFinanceiro') || Boolean(sessao.eu?.usuario.profissional_id)),
  remedio: () => sessao.pode('Prescrever') && Boolean(sessao.sistema.receita), pessoa: () => sessao.pode('VerFichaPaciente'),
};
/** Exemplos do que esta pessoa pode perguntar. */
export function exemplos(): string[] {
  const v: [Tema, string][] = [['valeu', 'A Silvea se pagou?'], ['confirmar', 'Quem falta confirmar amanhã?'], ['livre', 'Próximo horário livre'], ['entrou', 'Quanto entrou ontem?'], ['deve', 'Quem está devendo?'], ['faltou', 'Quem faltou nesta semana?'], ['acabando', 'O que está acabando?']];
  return v.filter(([t]) => PEDE[t]()).map(([, x]) => x).slice(0, 4);
}
/** Se dá para responder, sem ir buscar nada. A lacuna do atalho conta como um nome. */
export const sabe = (texto: string): boolean => {
  const p = entende(texto.replace(/_{2,}/g, 'fulana'), sessao.hoje);
  return Boolean(p && PEDE[p.tema]());
};
/** "Posso dar dipirona para a Nair" e "resumo do Lucas" são pergunta mesmo sem o ponto de interrogação. */
export const deAlguem = (texto: string): boolean => ['remedio', 'pessoa', 'proximo', 'repasse'].includes(entende(texto, sessao.hoje)?.tema ?? '') && sabe(texto);
