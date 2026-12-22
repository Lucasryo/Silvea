/** Pontos de partida para a folha. São exemplos de texto, não conduta: quem atende completa e assina. */
export interface Modelo { nome: string; sub: string; texto: string }
const t = (q: string, e: string, c: string, o: string): string => `Queixa\n${q}\n\nExame\n${e}\n\nConduta\n${c}\n\nOrientações\n${o}`;
export const MODELOS: Modelo[] = [
  { nome: 'Primeira consulta', sub: 'Queixa, antecedentes e exame geral', texto: t('Vem por ___, há ___.\nAntecedentes: ___. Remédios em uso: ___.', 'Bom estado geral, corado, hidratado. Pressão ___ por ___. Frequência ___.', '___', '___') },
  { nome: 'Retorno', sub: 'O que mudou desde a última vez', texto: t('Volta como combinado. Desde a última vez: ___.', 'Pressão ___ por ___. ___', '___\nRetorno em ___ dias.', '___') },
  { nome: 'Dor nas costas', sub: 'Início, irradiação e sinais de alerta', texto: t('Dor lombar há ___, piora com ___, melhora com ___. Desce para a perna: ___. Perda de força, febre ou alteração urinária: ___.', 'Marcha ___. Palpação lombar ___. Elevação da perna ___. Força e reflexos ___.', '___\nRetorno em ___ dias.', 'Evitar carregar peso. Voltar antes se perder força na perna, tiver febre ou não conseguir urinar.') },
  { nome: 'Resfriado ou gripe', sub: 'Sintomas, garganta e pulmão', texto: t('Há ___ dias com ___. Febre: ___. Falta de ar: ___.', 'Garganta ___. Ouvidos ___. Pulmões ___. Temperatura ___.', '___', 'Beber água e descansar. Voltar se tiver falta de ar ou febre por mais de ___ dias.') },
  { nome: 'Pressão alta', sub: 'Medidas, adesão e metas', texto: t('Medidas em casa: ___. Toma os remédios todos os dias: ___. Tontura, inchaço ou tosse: ___.', 'Pressão ___ por ___ sentada. Coração ___. Pernas sem inchaço.', '___\nRetorno em ___ dias.', 'Menos sal, caminhar ___ vezes por semana e medir a pressão ___.') },
];
/** Frases que já vêm prontas. As da pessoa e da clínica aparecem antes. */
export const FRASES: { atalho: string; texto: string }[] = [
  { atalho: 'normal', texto: 'Bom estado geral, corado, hidratado, sem febre.' },
  { atalho: 'pressao', texto: 'Pressão ___ por ___, frequência ___.' },
  { atalho: 'retorno', texto: 'Retorno em ___ dias.' },
  { atalho: 'alerta', texto: 'Voltar antes se ___.' },
  { atalho: 'dor', texto: 'Dor em ___, há ___, força ___ de 10.' },
];
