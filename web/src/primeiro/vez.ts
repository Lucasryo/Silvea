import type { Chegada, Marco } from './chegada.svelte';

/** Quem está na tela, no que muda o cartão. */
export interface Pessoa { gerencia: boolean; /** Marca horário ou recebe no balcão. */ balcao: boolean; assina: boolean; recebe: boolean; semPin: boolean; semRegistro: boolean; tem: (modulo: string) => boolean; /** A profissão receita. */ receita: boolean }
/** O que se abre ao tocar: um endereço, ou uma das janelas de Hoje. */
export type Faz = { vai: string } | { abre: 'pin' | 'registro' | 'fecha' };
export interface Vez { id: string; t: string; d: string; botao: string; faz: Faz; /** Sem isto o sistema não anda: não se dispensa. */ fica?: boolean; marco?: Marco; /** A ideia que o marco leva. Dispensado o marco, ela não volta em outro dia. */ ideia?: string }

interface Ideia { id: string; t: string; botao: string; vai: string }
const NADA: Record<number, string> = { 7: 'O que faz diferença na primeira semana já está ligado.', 14: 'O que costuma faltar na segunda semana já está em uso.', 30: 'Do que a Silvea tem para os primeiros dias, não falta nada.' };
/**
 * O conselho de cada marco, tirado do que a clínica ainda não usa. Cada dia tem os seus: na primeira semana, a porta; na
 * segunda, o dinheiro; no fim do mês, a equipe e os números. O que já se usa ou se recusou não aparece.
 */
export function sugestao(c: Chegada, tem: Pessoa['tem'], dia: number): Ideia | null {
  const f = c.fatos!, ha = f.guia_ha ?? 0;
  const l: Record<number, (Ideia & { serve: boolean })[]> = {
    7: [
      { id: 'dois_passos', serve: !f.dois_passos, t: 'Ponha um código do celular na sua entrada: é a conta que alcança tudo.', botao: 'Proteger a minha conta', vai: '/conta?em=fator' },
      { id: 'ideia_online', serve: !f.marca_online && tem('agendamento_online'), t: 'Deixe o paciente marcar sozinho nas vagas que você escolher.', botao: 'Escolher o que abre', vai: '/servicos' },
    ],
    14: [
      { id: 'guia', serve: ha >= 7, t: `Há guia de convênio esperando há ${ha} dias. A operadora só paga o que recebe.`, botao: 'Ver as guias', vai: '/convenios' },
      { id: 'ideia_pix', serve: !f.pix_do_banco && c.recebe !== 'convenio' && tem('pix_automatico'), t: 'Ligue o Pix do seu banco: quem paga dá baixa sozinho.', botao: 'Ligar o Pix', vai: '/clinica?em=pix' },
      { id: 'caixa', serve: !f.fechou && c.recebe !== 'convenio', t: 'O caixa ainda não foi fechado nenhuma vez. Um minuto por dia evita procurar diferença no fim do mês.', botao: 'Abrir o caixa', vai: '/caixa' },
    ],
    30: [
      { id: 'equipe', serve: c.com !== null && c.com !== 'sozinho' && f.equipe < 2, t: 'Você ainda entra sozinho. Cada pessoa da equipe tem a própria senha e vê só o que é dela.', botao: c.com === 'secretaria' ? 'Dar acesso à secretária' : 'Chamar a equipe', vai: '/comecar/equipe' },
      { id: 'ideia_relatorios', serve: true, t: 'Já há um mês para comparar: veja de onde vem o dinheiro e quem está para voltar.', botao: 'Abrir os relatórios', vai: '/relatorios' },
    ],
  };
  return l[dia]?.find((x) => x.serve && !c.vistos.includes(x.id)) ?? null;
}

/** A primeira receita já saiu e o papel da clínica ainda não está inteiro. */
export const cobraOPapel = (c: Chegada | null): boolean => Boolean(c?.fatos?.receitou && !c.fatos.papel_completo && !c.vistos.includes('papel'));

/**
 * A próxima coisa que vale a pena, uma só. A ordem é a do que mais trava. Cada uma sai sozinha quando acontece de
 * verdade, e a que se dispensa não volta.
 */
export function vez(c: Chegada, p: Pessoa): Vez | null {
  const f = c.fatos;
  if (!f || c.dia === null) return null;
  const liga = c.marco && sugestao(c, p.tem, c.marco.dia), atende = p.assina, com = c.com !== null && c.com !== 'sozinho';
  const guia: Vez | false = f.guia_de !== null && { id: 'guia', t: 'A primeira guia de convênio está pronta', d: 'Confira, e imprima ou copie campo por campo no portal da operadora. Quem envia é você.', botao: 'Abrir a guia', faz: { vai: `/convenios/${f.guia_de}/guias` } };
  const registro: Vez = { id: 'registro', t: 'Falta o seu registro no conselho', d: `Sem ele você não assina ${p.receita ? 'receita nem documento' : 'documento'}.`, botao: 'Pôr o registro', faz: { abre: 'registro' }, fica: true };
  const l: (Vez | false)[] = [
    // Quem foi convidado para atender começa por ele: é o que abre a agenda e o prontuário dele.
    p.semRegistro && !p.gerencia && registro,
    p.gerencia && !f.marcou && { id: 'comecar', t: 'Falta pouco para o primeiro horário', d: 'Continue de onde parou. Cada passo já vem preenchido.', botao: 'Continuar o primeiro dia', faz: { vai: '/comecar' }, fica: true },
    p.semPin && { id: 'pin', t: 'Crie o seu PIN', d: 'É o número que assina, encerra e confirma por você.', botao: 'Criar o PIN', faz: { abre: 'pin' }, fica: true },
    p.semRegistro && registro,
    // Guia nova vem primeiro. A que ficou para depois não segura o resto: desce para o fim da fila.
    (f.guia_ha ?? 0) <= 2 && guia,
    p.gerencia && c.marco !== null && c.marco.horarios + c.marco.consultas > 0 && { id: `marco_${c.marco.dia}`, t: '', d: liga?.t ?? NADA[c.marco.dia] ?? '', botao: liga?.botao ?? '', faz: { vai: liga?.vai ?? '/' }, marco: c.marco, ideia: liga?.id },
    (atende || p.balcao) && f.encerradas === 0 && { id: 'ensaio', t: 'Ensaie antes do primeiro paciente', d: atende ? `Chegar, escrever, ${p.receita ? 'receitar' : 'entregar o papel'} e receber, com um paciente inventado. Nada fica gravado.` : 'Receber quem chega e cobrar, com um paciente inventado. Nada fica gravado.', botao: 'Ensaiar uma consulta', faz: { vai: '/ensaio' } },
    cobraOPapel(c) && p.gerencia && { id: 'papel', t: 'A sua receita já saiu. Confira o papel', d: 'Falta endereço ou documento da clínica, e a farmácia olha os dois.', botao: 'Completar o papel', faz: { vai: '/comecar/dados' } },
    p.recebe && f.recebeu_hoje && f.acabou_o_dia && !f.fechou && { id: 'caixa', t: 'O dia acabou. Feche o caixa', d: 'Um minuto: o que entrou, em dinheiro, Pix e cartão, e a gaveta contada.', botao: 'Fechar o dia', faz: { abre: 'fecha' } },
    p.gerencia && com && f.encerradas >= 3 && f.equipe < 2 && { id: 'equipe', t: 'A clínica já anda. Chame quem trabalha com você', d: 'Cada pessoa entra com a própria senha e vê só o que é dela.', botao: c.com === 'secretaria' ? 'Dar acesso à secretária' : 'Chamar a equipe', faz: { vai: '/comecar/equipe' } },
    p.gerencia && !f.dois_passos && (c.dia >= 3 || f.encerradas >= 3) && { id: 'dois_passos', t: 'Proteja a sua entrada', d: 'A sua conta alcança tudo. Um código do celular impede que só a senha abra a clínica.', botao: 'Ligar os dois passos', faz: { vai: '/conta?em=fator' } },
    guia,
  ];
  return l.find((x): x is Vez => x !== false && (x.fica || !c.vistos.includes(x.id))) ?? null;
}
