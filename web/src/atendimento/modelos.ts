import type { AreaId } from '../areas/tipos';

/** Pontos de partida para a folha. São exemplos de texto, não conduta: quem atende completa e assina. */
export interface Modelo { nome: string; sub: string; texto: string }
const t = (q: string, e: string, c: string, o: string): string => [q, e, `Conduta: ${c}`, o].filter(Boolean).join('\n\n');
const MEDICA: Modelo[] = [
  { nome: 'Primeira consulta', sub: 'O motivo, antecedentes e exame geral', texto: t('Vem por ___, há ___.\nAntecedentes: ___. Remédios em uso: ___.', 'Bom estado geral, corado, hidratado. Pressão ___ por ___. Frequência ___.', '___', '') },
  { nome: 'Retorno', sub: 'O que mudou desde a última vez', texto: t('Volta como combinado. Desde a última vez: ___.', 'Pressão ___ por ___. ___', '___\nRetorno em ___ dias.', '') },
  { nome: 'Dor nas costas', sub: 'Início, irradiação e sinais de alerta', texto: t('Dor lombar há ___, piora com ___, melhora com ___. Desce para a perna: ___. Perda de força, febre ou alteração urinária: ___.', 'Marcha ___. Palpação lombar ___. Elevação da perna ___. Força e reflexos ___.', '___\nRetorno em ___ dias.', 'Evitar carregar peso. Voltar antes se perder força na perna, tiver febre ou não conseguir urinar.') },
  { nome: 'Resfriado ou gripe', sub: 'Sintomas, garganta e pulmão', texto: t('Há ___ dias com ___. Febre: ___. Falta de ar: ___.', 'Garganta ___. Ouvidos ___. Pulmões ___. Temperatura ___.', '___', 'Beber água e descansar. Voltar se tiver falta de ar ou febre por mais de ___ dias.') },
  { nome: 'Pressão alta', sub: 'Medidas, adesão e metas', texto: t('Medidas em casa: ___. Toma os remédios todos os dias: ___. Tontura, inchaço ou tosse: ___.', 'Pressão ___ por ___ sentada. Coração ___. Pernas sem inchaço.', '___\nRetorno em ___ dias.', 'Menos sal, caminhar ___ vezes por semana e medir a pressão ___.') },
];
const junta = (...p: string[]): string => p.join('\n\n');
/** Cada profissão começa do seu jeito: ninguém vê o modelo da outra. */
const MODELOS: Record<AreaId, Modelo[]> = {
  medica: MEDICA,
  odonto: [
    { nome: 'Primeira consulta', sub: 'O motivo, saúde geral e a boca', texto: junta('Vem por ___, há ___.\nSaúde geral: ___. Remédios em uso: ___.', 'Gengiva ___. Dentes ___. Mordida ___.', 'Conduta: ___') },
    { nome: 'Dor de dente', sub: 'Onde, desde quando e o que piora', texto: junta('Dor no dente ___, há ___. Piora com ___. Acorda de noite: ___.', 'Teste de frio ___. Percussão ___. Inchaço ___.', 'Conduta: ___\nRetorno em ___ dias.') },
    { nome: 'Retorno', sub: 'O que mudou desde a última vez', texto: junta('Volta como combinado. Desde a última vez: ___.', 'Dente ___: ___. Mordida ___.', 'Conduta: ___\nRetorno em ___ dias.') },
  ],
  nutricao: [
    { nome: 'Primeira consulta', sub: 'O objetivo, a rotina e o que come', texto: junta('Quer ___. Já tentou ___.\nSaúde: ___. Não come: ___.', 'Acorda às ___, dorme às ___. Come fora ___ vezes por semana. Água por dia: ___. Atividade: ___.', 'Combinado: ___\nRetorno em ___ dias.') },
    { nome: 'Retorno', sub: 'O que deu certo e o que foi difícil', texto: junta('Desde a última vez: ___. Deu certo: ___. Foi difícil: ___.', 'Fome ___. Sono ___. Intestino ___.', 'Combinado: ___\nRetorno em ___ dias.') },
  ],
  veterinaria: [
    { nome: 'Primeira consulta', sub: 'O motivo, a rotina e o exame', texto: junta('O tutor conta ___, há ___.\nCome ___. Bebe ___. Vacinas ___. Vive em ___.', 'Atitude ___. Mucosas ___. Hidratação ___. Temperatura ___.', 'Conduta: ___') },
    { nome: 'Vômito ou diarreia', sub: 'Desde quando, quantas vezes e o que comeu', texto: junta('Há ___, ___ vezes por dia. Comeu ___. Tem sangue: ___. Bebe água: ___.', 'Hidratação ___. Barriga ___. Temperatura ___.', 'Conduta: ___\nRetorno em ___ dias.') },
    { nome: 'Retorno', sub: 'O que mudou desde a última vez', texto: junta('O tutor conta que ___. Tomou tudo como combinado: ___.', 'Exame: ___.', 'Conduta: ___\nRetorno em ___ dias.') },
  ],
  psicologia: [
    { nome: 'Primeira sessão', sub: 'O que trouxe a pessoa e o combinado', texto: junta('Procura atendimento por ___.\nO que espera: ___.', 'Combinado: sessões ___, às ___.') },
    { nome: 'Sessão', sub: 'O tema, o que foi feito e o próximo passo', texto: junta('Tema da sessão: ___.', 'O que foi trabalhado: ___.', 'Para a próxima: ___.') },
    { nome: 'Encerramento', sub: 'O caminho feito e o que fica', texto: junta('Encerra o acompanhamento por ___.', 'Caminho feito: ___.', 'Se precisar, voltar a procurar: ___.') },
  ],
  fisioterapia: [
    { nome: 'Avaliação', sub: 'A queixa, o que não consegue fazer e o exame', texto: junta('Sente ___, há ___. Não consegue ___.', 'Dor ___ de 10. Movimento ___. Força ___.', 'Meta: ___\nPlano: ___ sessões, ___ por semana.') },
    { nome: 'Sessão', sub: 'Como chegou, o que fez e como saiu', texto: junta('Chegou com dor ___ de 10. Desde a última vez: ___.', 'Fez ___.', 'Saiu com dor ___ de 10. Para a próxima: ___.') },
    { nome: 'Alta', sub: 'O que mudou do começo até aqui', texto: junta('No começo: ___. Hoje: ___.', 'Segue em casa com ___.') },
  ],
  fono: [
    { nome: 'Avaliação', sub: 'A queixa e o que foi observado', texto: junta('Vem por ___, há ___. Quem percebeu: ___.', 'Fala ___. Voz ___. Ao engolir: ___.', 'Meta: ___\nPlano: ___ sessões, ___ por semana.') },
    { nome: 'Sessão', sub: 'O que treinou e como respondeu', texto: junta('Desde a última vez: ___.', 'Treinou ___. Acertou ___ de ___.', 'Para casa: ___.') },
  ],
  terapia_ocupacional: [
    { nome: 'Avaliação', sub: 'A rotina e onde precisa de ajuda', texto: junta('Vem por ___. Mora com ___.', 'Faz sem ajuda: ___. Precisa de ajuda em: ___.', 'Meta: ___\nPlano: ___ sessões, ___ por semana.') },
    { nome: 'Sessão', sub: 'A atividade e quanta ajuda precisou', texto: junta('Desde a última vez: ___.', 'Atividade: ___. Ajuda: ___.', 'Para casa: ___.') },
  ],
  estetica: [
    { nome: 'Avaliação', sub: 'O que incomoda, os cuidados e a pele', texto: junta('Incomoda ___, há ___. Já fez ___.\nUsa na pele: ___. Toma sol: ___.', 'Pele ___. Região: ___.', 'Plano: ___ sessões, a cada ___ dias.') },
    { nome: 'Sessão', sub: 'O que foi feito e como a pele reagiu', texto: junta('Desde a última vez: ___.', 'Fez ___ em ___. Pele logo depois: ___.', 'Cuidados em casa: ___. Próxima em ___ dias.') },
  ],
  podologia: [
    { nome: 'Avaliação', sub: 'O que incomoda, a saúde e os pés', texto: junta('Incomoda ___, há ___. Tem diabetes: ___.', 'Pele ___. Unhas ___. Sensibilidade ___. Calçado ___.', 'Plano: ___ sessões, a cada ___ dias.') },
    { nome: 'Sessão', sub: 'O que foi feito e os cuidados', texto: junta('Desde a última vez: ___.', 'Fez ___ em ___.', 'Cuidados em casa: ___. Próxima em ___ dias.') },
  ],
};
export const modelosDe = (area: AreaId): Modelo[] => MODELOS[area];
