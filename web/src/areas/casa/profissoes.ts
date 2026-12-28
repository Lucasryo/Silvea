import type { AreaId } from '../tipos';

// Fica fora de regra.ts porque a consulta inteira importa a regra, e estes textos só servem a quem abre a parte de casa.
/** Os exemplos dos campos: quantas vezes e o recado. Exercício de fisioterapia não serve para quem cuida da fala ou da cabeça. */
export interface Exemplo { quantas: string; recado: string }
/** Como a profissão chama isto, e o que costuma entrar. São pontos de partida escritos por nós: quem passa é a pessoa. */
export const EM_CASA: Partial<Record<AreaId, { nome: string; vazio: string; prontos: string[]; exemplo: Exemplo }>> = {
  nutricao: {
    nome: 'Da semana', vazio: 'O diário do que comeu e as metas da semana, no celular, sem senha.',
    prontos: ['Anotar o que comeu, 4x ao dia: antes ou logo depois, do jeito que lembrar', 'Tomar água, 6x ao dia: um copo por vez', 'Comer fruta, 2x ao dia', 'Cozinhar em casa, seg qua e sex', 'Anotar a fome antes de comer, 3x ao dia: de 0 a 10', 'Caminhar 30 min, seg a sex'],
    exemplo: { quantas: '2 porções', recado: 'Se algo não couber no dia, anote mesmo assim. A gente ajusta junto.' },
  },
  psicologia: {
    nome: 'Entre sessões', vazio: 'Uma tarefa ou uma anotação até a próxima sessão. Só você vê o que a pessoa escreve.',
    prontos: ['Como foi o dia, humor?', 'Registrar um momento difícil: onde estava, o que pensou, o que sentiu, o que fez', 'Respirar devagar 5 min, 2x ao dia', 'Fazer uma coisa de que gosta, humor?', 'Anotar três coisas do dia: do tamanho que forem', 'Desligar a tela 30 min antes de dormir'],
    exemplo: { quantas: '10 minutos', recado: 'Não precisa ficar perfeito. Escreva do seu jeito, e a gente conversa na próxima sessão.' },
  },
  fisioterapia: {
    nome: 'Exercícios em casa', vazio: 'Três a cinco exercícios. Mais do que isso, quase ninguém faz.',
    prontos: ['Elevar a perna esticada 3x10, dor?', 'Alongar a panturrilha 3x30s, 2x ao dia', 'Sentar e levantar da cadeira 3x8, seg qua e sex, dor?', 'Subir e descer um degrau 3x10', 'Gelo 15 min, 2x ao dia: com pano entre o gelo e a pele', 'Caminhar 20 min, dor?'],
    exemplo: { quantas: '3 vezes de 12', recado: 'Se doer mais do que hoje, pare e me chame.' },
  },
  fono: {
    nome: 'Treino em casa', vazio: 'Pouco e todo dia vale mais do que muito de uma vez.',
    prontos: ['Vibrar os lábios 3x10, 2x ao dia', 'Ler em voz alta 5 min', 'Repetir a lista de palavras, 2x ao dia: a lista está com quem cuida', 'Beber água em goles pequenos: queixo para baixo ao engolir', 'Anotar engasgos: com o quê, e em que hora'],
    exemplo: { quantas: '3 vezes de 10', recado: 'Se engasgar ou ficar rouco, pare e me chame.' },
  },
  terapia_ocupacional: {
    nome: 'Treino em casa', vazio: 'A atividade do dia vira treino, no lugar onde ela acontece.',
    prontos: ['Vestir a blusa sem ajuda', 'Abotoar três botões, 2x ao dia', 'Passar grãos de um pote para outro 5 min', 'Preparar o próprio lanche, seg qua e sex', 'Anotar o que foi difícil hoje'],
    exemplo: { quantas: '5 minutos', recado: 'Faça sem pressa, no lugar de sempre. Se cansar, pare e continue depois.' },
  },
  veterinaria: {
    nome: 'Cuidados em casa', vazio: 'O que o tutor faz em casa, marcado por ele no celular.',
    prontos: ['Dar o remédio, 2x ao dia: junto da comida', 'Olhar o curativo, 2x ao dia: seco e sem cheiro', 'Anotar se comeu e bebeu, 2x ao dia', 'Passeio curto na guia 10 min, 2x ao dia', 'Manter o colar o dia inteiro', 'Escovar os dentes, seg qua e sex'],
    exemplo: { quantas: '1 comprimido', recado: 'Se parar de comer ou de beber, me chame no mesmo dia.' },
  },
  estetica: {
    nome: 'Cuidados em casa', vazio: 'O que fazer com a pele até a volta.',
    prontos: ['Passar o protetor solar, 3x ao dia', 'Lavar o rosto, 2x ao dia: água fria e sabonete neutro', 'Não massagear a região: por 24 horas', 'Hidratar a pele, 2x ao dia', 'Anotar vermelhidão ou inchaço'],
    exemplo: { quantas: '1 camada fina', recado: 'Se arder ou ficar vermelho, pare de passar e me chame.' },
  },
  podologia: {
    nome: 'Cuidados em casa', vazio: 'O que fazer com os pés até a volta.',
    prontos: ['Olhar os dois pés: sola, entre os dedos e calcanhar', 'Secar entre os dedos, 2x ao dia', 'Hidratar os pés: menos entre os dedos', 'Trocar o curativo', 'Usar sapato folgado'],
    exemplo: { quantas: '1 camada fina', recado: 'Se aparecer ferida, calor ou secreção, me chame no mesmo dia.' },
  },
};
export const emCasa = (areas: AreaId[]): { nome: string; vazio: string; prontos: string[]; exemplo: Exemplo } => areas.map((a) => EM_CASA[a]).find(Boolean) ?? { nome: 'Em casa', vazio: 'O que a pessoa faz até a próxima vez, marcado por ela no celular.', prontos: [], exemplo: { quantas: '20 minutos', recado: 'Se algo não for bem, pare e me chame.' } };
