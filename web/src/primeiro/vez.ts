import type { Chegada, Marco } from './chegada.svelte';

/** Quem está na tela, no que muda o cartão. */
export interface Pessoa { gerencia: boolean; /** Marca horário ou recebe no balcão. */ balcao: boolean; assina: boolean; recebe: boolean; semPin: boolean; semRegistro: boolean; tem: (modulo: string) => boolean; /** A profissão receita. */ receita: boolean }
/** O que se abre ao tocar: um endereço, ou uma das janelas de Hoje. */
export type Faz = { vai: string } | { abre: 'pin' | 'registro' | 'fecha' };
export interface Vez { id: string; t: string; d: string; botao: string; faz: Faz; /** Sem isto o sistema não anda: não se dispensa. */ fica?: boolean; marco?: Marco }

/** Uma ideia do que ligar agora, escolhida pelo que a clínica ainda não usa. */
export function sugestao(c: Chegada, tem: Pessoa['tem']): { t: string; botao: string; vai: string } {
  const f = c.fatos!;
  const l = [
    { ja: f.dois_passos, t: 'Ponha um código do celular na sua entrada: é a conta que alcança tudo.', botao: 'Proteger a minha conta', vai: '/conta?em=fator' },
    { ja: f.pix_do_banco || c.recebe === 'convenio' || !tem('pix_automatico'), t: 'Ligue o Pix do seu banco: quem paga dá baixa sozinho.', botao: 'Ligar o Pix', vai: '/clinica?em=pix' },
    { ja: f.marca_online || !tem('agendamento_online'), t: 'Deixe o paciente marcar sozinho nas vagas que você escolher.', botao: 'Escolher o que abre', vai: '/servicos' },
  ];
  return l.find((x) => !x.ja) ?? { t: 'Veja de onde vem o dinheiro e quem está para voltar.', botao: 'Abrir os relatórios', vai: '/relatorios' };
}

/**
 * A próxima coisa que vale a pena, uma só. A ordem é a do que mais trava. Cada uma sai sozinha quando acontece de
 * verdade, e a que se dispensa não volta.
 */
export function vez(c: Chegada, p: Pessoa): Vez | null {
  const f = c.fatos;
  if (!f || c.dia === null) return null;
  const liga = sugestao(c, p.tem), atende = p.assina, com = c.com !== null && c.com !== 'sozinho';
  const l: (Vez | false)[] = [
    p.gerencia && !f.marcou && { id: 'comecar', t: 'Falta pouco para o primeiro horário', d: 'Continue de onde parou. Cada passo já vem preenchido.', botao: 'Continuar o primeiro dia', faz: { vai: '/comecar' }, fica: true },
    p.semPin && { id: 'pin', t: 'Crie o seu PIN', d: 'É o número que assina, encerra e confirma por você.', botao: 'Criar o PIN', faz: { abre: 'pin' }, fica: true },
    p.semRegistro && (p.gerencia
      ? { id: 'registro', t: 'Falta o seu registro no conselho', d: `Sem ele você não assina ${p.receita ? 'receita nem documento' : 'documento'}.`, botao: 'Pôr o registro', faz: { abre: 'registro' }, fica: true }
      : { id: 'registro', t: 'Falta o seu registro no conselho', d: 'Sem ele você não assina. Quem cuida da equipe cadastra para você, na sua ficha.', botao: '', faz: { vai: '/' } }),
    f.guia_de !== null && { id: 'guia', t: 'A primeira guia de convênio está pronta', d: 'Confira, e imprima ou copie campo por campo no portal da operadora. Quem envia é você.', botao: 'Abrir a guia', faz: { vai: `/convenios/${f.guia_de}/guias` } },
    p.gerencia && c.marco !== null && c.marco.horarios + c.marco.consultas > 0 && { id: `marco_${c.marco.dia}`, t: '', d: liga.t, botao: liga.botao, faz: { vai: liga.vai }, marco: c.marco },
    (atende || p.balcao) && f.encerradas === 0 && { id: 'ensaio', t: 'Ensaie antes do primeiro paciente', d: atende ? `Chegar, escrever, ${p.receita ? 'receitar' : 'entregar o papel'} e receber, com um paciente inventado. Nada fica gravado.` : 'Receber quem chega e cobrar, com um paciente inventado. Nada fica gravado.', botao: 'Ensaiar uma consulta', faz: { vai: '/ensaio' } },
    f.receitou && !f.papel_completo && p.gerencia && { id: 'papel', t: 'A sua receita já saiu. Confira o papel', d: 'Falta endereço ou documento da clínica, e a farmácia olha os dois.', botao: 'Completar o papel', faz: { vai: '/comecar/dados' } },
    p.recebe && f.recebeu_hoje && f.acabou_o_dia && !f.fechou && { id: 'caixa', t: 'O dia acabou. Feche o caixa', d: 'Um minuto: o que entrou, em dinheiro, Pix e cartão, e a gaveta contada.', botao: 'Fechar o dia', faz: { abre: 'fecha' } },
    p.gerencia && com && f.encerradas >= 3 && f.equipe < 2 && { id: 'equipe', t: 'A clínica já anda. Chame quem trabalha com você', d: 'Cada pessoa entra com a própria senha e vê só o que é dela.', botao: c.com === 'secretaria' ? 'Dar acesso à secretária' : 'Chamar a equipe', faz: { vai: '/comecar/equipe' } },
    p.gerencia && !f.dois_passos && (c.dia >= 3 || f.encerradas >= 3) && { id: 'dois_passos', t: 'Proteja a sua entrada', d: 'A sua conta alcança tudo. Um código do celular impede que só a senha abra a clínica.', botao: 'Ligar os dois passos', faz: { vai: '/conta?em=fator' } },
  ];
  return l.find((x): x is Vez => x !== false && (x.fica || !c.vistos.includes(x.id))) ?? null;
}
