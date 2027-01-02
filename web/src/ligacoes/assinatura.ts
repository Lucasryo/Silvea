import { reais } from '../nucleo/dinheiro';
import { diaCheio, MESES, partes } from '../nucleo/tempo';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

/** O que a clínica assina da Silvea, como o servidor conta em `GET /assinatura`. Do cartão, só os quatro últimos números. */
export type SituacaoAssinatura = 'marcada' | 'ativa' | 'atrasada' | 'cancelada';
export interface Assinatura {
  situacao: SituacaoAssinatura; plano: { id: string; nome: string }; valor: Centavos; como: 'cartao' | 'boleto' | null; final: string | null;
  cobra_em: Dia | null; pago_ate: Dia | null; cancela_em: Dia | null; atrasada_desde: Dia | null; leitura_em: Instante | null; versao: number;
  /** Com desconto: até que dia ele vai, e quanto se paga por mês depois. */
  volta?: { valor: Centavos; em: Dia } | null;
  /** Até este dia a Silvea devolve o que foi pago. Nulo quando já passou, ou quando nada foi pago. */
  devolve_ate?: Dia | null;
  /** O pedido do dinheiro de volta ainda sem fim. */
  pediu?: PedidoDeVolta | null;
}
/** `ate` é até quando a Silvea responde. */
export interface PedidoDeVolta { id: Id; em: Instante; ate: Instante | null; respondeu: boolean }
/** `valor` é o que sai na primeira cobrança, e `cheio` o que fica quando o desconto acaba. `vezes` são as cobranças com desconto. */
export interface PlanoParaAssinar { id: string; nome: string; valor: Centavos; cheio?: Centavos; desconto?: { vezes: number; do_cupom: boolean } | null; ate: number | null; cabe: boolean;
  /** Por mês, cada pessoa a mais. Nulo é que este plano não vende. */ pessoa?: Centavos | null; /** O plano sem as pessoas a mais e sem desconto. */ so_plano?: Centavos; /** Os módulos que ele não leva. */ fora?: string[] }
/** A troca para menos, já marcada para o dia da próxima cobrança. */
export interface TrocaMarcada { plano: { id: string; nome: string }; a_mais: number; valor: Centavos; em: Dia; ate: number | null }
export interface CupomGuardado { codigo: string; por_cento: number | null; valor: Centavos | null; meses: number }
export interface Cobranca { id: Id; valor: Centavos; situacao: 'aberta' | 'paga' | 'devolvida' | 'contestada' | 'perdida'; de: Dia; ate: Dia; paga_em: Dia | null; ver: string | null; /** O que já voltou de uma cobrança paga. */ devolvido?: Centavos | null }
export interface Conta {
  ligada: boolean; so_leitura: boolean; /** Nasceu pelo site e ainda não pagou. */ a_pagar?: boolean; /** Digitado e ainda não usado. */ cupom?: CupomGuardado | null; teste: { ate: Dia; dias: number } | null; plano: { id: string; nome: string } | null; /** O plano que a pessoa marcou da última vez que foi ao pagamento sem concluir. */ marcado?: string | null; pessoas: number;
  assinatura: Assinatura | null; planos: PlanoParaAssinar[]; comeca_em: Dia | null; abertas: boolean; faturas: Cobranca[]; termos: { versao: Dia; partes: [string, string][] };
  /** Dá para trocar de plano agora. */
  muda?: boolean;
  /** O cartão ainda não respondeu sobre uma troca. */
  mudando?: boolean;
  /** Quantas pessoas a mais a clínica paga, e quantas o plano dela tem sem elas. */
  a_mais?: { tem: number; ate: number | null };
  troca?: TrocaMarcada | null;
  /** De quem é a nota da mensalidade. Nulo enquanto ninguém preencheu: sem ela não se paga. */
  nota?: DadosDaNota | null;
  /** O preço que sobe, avisado com 30 dias. */
  aumento?: { de: Centavos; para: Centavos; em: Dia } | null;
  /** O e-mail de quem comprou. Enquanto ele não confirma pelo link, dá para corrigir daqui. */
  email?: { endereco: string; confirmado: boolean; corrige: boolean } | null;
  /** O dia em que o endereço de quem nunca pagou fica livre para outra clínica. */
  solta_em?: Dia | null;
}
export interface DadosDaNota { documento: string; nome: string; cep: string; endereco: string; numero: string; complemento: string | null; bairro: string; cidade: string; uf: string }
/** O que ainda falta para a nota sair, em ordem de tela. Vazio é tudo certo. */
export function faltaNaNota(v: Record<string, string>, documentoCerto: (d: string) => boolean): string {
  const t = (k: string): string => (v[k] ?? '').trim();
  if (!documentoCerto(t('documento'))) return 'Confira o CPF ou o CNPJ: algum número não bate.';
  if (t('nome').length < 2) return 'Falta o nome que vai na nota.';
  if (t('rua').length < 2 || !t('numero') || t('bairro').length < 2) return 'Faltam a rua, o número ou o bairro.';
  if (t('cep').replace(/\D/g, '').length !== 8) return 'O CEP tem 8 números.';
  if (t('cidade').length < 2 || t('uf').length !== 2) return 'Escreva a cidade com o estado, como São Paulo, SP.';
  return '';
}
export const diaDoAumento = (a: NonNullable<Conta['aumento']>): string => `A mensalidade passa de ${reais(a.de)} para ${reais(a.para)} na cobrança de ${noDia(a.em)}.`;

/** Quantas pessoas ainda podem ganhar acesso. Nulo é sem limite, ou servidor que não diz. */
export const sobra = (c: Conta): number | null => (c.a_mais?.ate == null ? null : Math.max(0, c.a_mais.ate + c.a_mais.tem - c.pessoas));

/** `13 de janeiro`. As datas daqui estão sempre a poucas semanas: o ano só faria barulho. */
export const noDia = (d: Dia): string => `${Number(d.slice(8)) === 1 ? '1º' : Number(d.slice(8))} de ${MESES[Number(d.slice(5, 7)) - 1]}`;
/** A primeira cobrança que o cartão recusou: ela continua aberta, e é por ela que se tenta de novo. */
export const pendente = (c: Conta): Cobranca | undefined => (c.assinatura ? undefined : c.faturas.find((f) => f.situacao === 'aberta'));
/** Quem ainda não assina, ou já terminou, escolhe um plano. Com a primeira cobrança aberta, não: seria cobrar duas vezes. */
export const escolhe = (c: Conta): boolean => c.ligada && (!c.assinatura || c.assinatura.situacao === 'cancelada') && !pendente(c);
/** Onde esta aba guarda o plano que a pessoa tocou. */
export const MARCADO = 'silvea.plano';
/** O que a pessoa escolheu: o que levou ao pagamento da última vez ou, se nunca foi, o da clínica. */
export const escolhidoAntes = (c: Conta): string | null => c.marcado ?? c.plano?.id ?? null;
/** Vale o último que a pessoa marcou: o desta tela, o que ela levou ao pagamento, o da clínica. Se a equipe não cabe em nenhum, o mais barato em que cabe: a ordem dos planos é a do site, e não a do tamanho. */
export const planoDeSaida = (c: Conta, tocado: string | null = null): string | null => ([tocado, c.marcado, c.plano?.id].flatMap((id) => c.planos.find((p) => p.id === id && p.cabe) ?? [])[0] ?? c.planos.filter((p) => p.cabe).sort((a, b) => a.valor - b.valor)[0])?.id ?? null;
export const porQueNao = (p: PlanoParaAssinar, pessoas: number): string => `Não cabe: a clínica tem ${pessoas} pessoas, e ele leva ${p.ate === 1 ? 'uma' : `até ${p.ate}`}`;
export const leva = (p: Pick<PlanoParaAssinar, 'ate'>): string => (p.ate === null ? 'Pessoas sem limite' : p.ate === 1 ? 'Uma pessoa' : `Até ${p.ate} pessoas`);
/** `2 pessoas a mais`. */
export const aMais = (n: number): string => `${n} ${n === 1 ? 'pessoa' : 'pessoas'} a mais`;
export const comoPaga = (a: Assinatura): string => (a.como === 'cartao' ? `Cartão${a.final ? ` com final ${a.final}` : ''}` : '');

/** Onde o cartão se digita, dito do jeito de quem paga. */
export const PAGINA = 'página segura da empresa de pagamento';
/** O nome e o preço do que se vai pagar, sempre à vista antes de sair para o Stripe. */
export const oQuePaga = (p: PlanoParaAssinar): string => `Plano ${p.nome}, ${reais(p.valor)}${p.desconto && p.cheio ? ' na primeira cobrança' : ' por mês'}`;
/** Quem compra lê, antes de pagar, quantas vezes o desconto vale e quanto fica depois. */
export function porQuanto(p: PlanoParaAssinar): string {
  if (!p.desconto || !p.cheio) return '';
  const n = p.desconto.vezes;
  return `${n === 1 ? 'A primeira cobrança sai' : `As ${n} primeiras cobranças saem`} por ${reais(p.valor)}. Depois, ${reais(p.cheio)} por mês.`;
}
export const oCupom = (c: CupomGuardado): string => `${c.por_cento === null ? reais(c.valor ?? 0) : `${c.por_cento}%`} a menos ${c.meses === 1 ? 'no primeiro mês' : `por ${c.meses} meses`}`;
/** O cupom está guardado e mesmo assim não mexe neste preço: melhor dizer por quê do que deixar a pessoa procurar. */
export function cupomParado(c: Conta, p: PlanoParaAssinar | undefined): string {
  if (!c.cupom || !p || p.desconto?.do_cupom) return '';
  return p.desconto ? 'Este plano já tem um desconto combinado, e os dois não se somam.' : 'Neste plano ele não vale.';
}
/** Quem já assina com desconto sabe desde já quando ele acaba. */
export const voltaA = (s: Assinatura | null): string => (s?.volta && !s.cancela_em && s.situacao !== 'cancelada' ? `O desconto vai até ${diaCheio(s.volta.em)}. Depois, ${reais(s.volta.valor)} por mês.` : '');
/** Nunca pagou nada: a promessa de devolver ainda está por começar. */
export const nuncaPagou = (c: Conta): boolean => !c.assinatura && !c.faturas.some((f) => f.situacao !== 'aberta');

/** A volta da página do Stripe: conferindo, demorou, ou voltou sem pagar. */
export type Volta = '' | 'conferindo' | 'demora' | 'sem';
export interface Dita { frase: string; resto: string; pede: boolean }
/** A situação em uma frase, e o que vem depois dela. Nunca diz que pagou antes de o servidor dizer. */
export function situa(c: Conta, hoje: Dia, fuso: string): Dita {
  const s = c.assinatura;
  const d = (frase: string, resto: string, pede = false): Dita => ({ frase, resto, pede });
  const leitura = s?.leitura_em ? `Se o pagamento não passar antes, a clínica fica só para leitura em ${noDia(partes(s.leitura_em, fuso).dia)}. Nada se apaga.` : '';
  const desde = (liga: string): string => (s?.atrasada_desde ? ` ${liga} ${noDia(s.atrasada_desde)}` : '');
  if (c.a_pagar && !s) return pendente(c) ? d('O pagamento não passou.', 'Dá para tentar de novo, com o mesmo cartão ou com outro. Quando passar, a clínica abre.', true) : d('Falta só o pagamento.', 'A clínica já está montada, e abre assim que ele entrar.');
  if (c.so_leitura) {
    const f = 'Só para leitura.';
    if (s?.situacao === 'atrasada' || s?.situacao === 'cancelada')
      return d(f, `${s.situacao === 'cancelada' ? `A assinatura terminou${desde('em')}` : `Falta o pagamento${desde('de')}`}. Nada se perdeu. Depois que o pagamento entra, tudo volta sozinho.`, true);
    if (s) return d(f, 'O pagamento está em dia, e mesmo assim a clínica está parada. Fale com a Silvea para voltar a gravar.', true);
    return d(f, 'Nada se perdeu: dá para ler, imprimir e levar os dados. Depois que o pagamento entra, tudo volta sozinho.', true);
  }
  if (!s) {
    if (pendente(c)) return d('O primeiro pagamento ainda não passou.', 'Dá para tentar de novo, com o mesmo cartão ou com outro. Quando passar, a assinatura começa.', true);
    if (c.teste) return c.teste.ate >= hoje ? d(`Teste até ${noDia(c.teste.ate)}.`, 'Nada é cobrado sozinho.') : d(`O teste terminou em ${noDia(c.teste.ate)}.`, 'Está tudo funcionando, e nada se apagou.');
    return d(c.plano ? `Plano ${c.plano.nome}.` : 'Sem plano marcado.', 'A clínica ainda não assina por aqui.');
  }
  const preco = `${s.plano.nome}${c.a_mais?.tem ? ` com ${aMais(c.a_mais.tem)}` : ''}, ${reais(s.valor)} por mês.`;
  if (s.situacao === 'atrasada')
    return d(`O pagamento${desde('de')} não passou.`, leitura || 'Está tudo funcionando. Dá para trocar o cartão ou tentar de novo na página do pagamento.', true);
  if (s.situacao === 'cancelada') return d(`A assinatura terminou${desde('em')}.`, leitura || 'Está tudo funcionando. Para continuar, é só assinar de novo.', true);
  if (s.cancela_em) return d(`Cancelada, vale até ${noDia(s.cancela_em)}.`, 'Até lá, tudo continua funcionando, e nada mais é cobrado.');
  if (s.situacao === 'marcada') return d(preco, s.cobra_em ? `A primeira cobrança é em ${noDia(s.cobra_em)}. Até lá, é teste.` : 'Até a primeira cobrança, é teste.');
  return d(preco, s.cobra_em ? `Próxima cobrança em ${noDia(s.cobra_em)}.` : '');
}

/** O andamento de quem já pediu o dinheiro de volta. */
export function andamento(p: PedidoDeVolta, fuso: string, agora = new Date().toISOString()): { forte: string; resto: string; botao: string } {
  const dia = (i: Instante): string => noDia(partes(i, fuso).dia);
  const forte = `Você pediu o dinheiro de volta em ${dia(p.em)}.`;
  if (p.respondeu) return { forte, resto: 'A Silvea respondeu, e espera por você.', botao: 'Ler a resposta' };
  return { forte, botao: 'Ver o pedido', resto: !p.ate ? 'Uma pessoa da Silvea está vendo.' : Date.parse(p.ate) < Date.parse(agora) ? `A resposta era até ${dia(p.ate)} e está atrasada. Se quiser, escreva no pedido.` : `Respondemos até ${dia(p.ate)}.` };
}
/** Uma parte voltou, e a cobrança segue paga. */
export const voltouParte = (f: Cobranca): string => (f.situacao === 'paga' && f.devolvido ? `${reais(f.devolvido)} devolvidos` : '');
export const COBRADA: Record<Cobranca['situacao'], { t: string; tom: string; ver: string }> = {
  aberta: { t: 'Em aberto', tom: '', ver: 'Ver a cobrança' }, paga: { t: 'Paga', tom: 'feito', ver: 'Ver o recibo' }, devolvida: { t: 'Devolvida', tom: '', ver: 'Ver o recibo' },
  contestada: { t: 'Contestada', tom: 'atencao', ver: 'Ver a cobrança' }, perdida: { t: 'Não foi paga', tom: 'atencao', ver: 'Ver a cobrança' },
};
/** Quantos segundos esperar antes de cada pergunta: o pagamento costuma chegar logo. Perto de um minuto, e para. */
export const VOLTAS = [0, 2, 3, 4, 5, 6, 8, 8, 10, 12];
/** O servidor já disse que a assinatura vale? Cobrança aberta ainda não é resposta: o cartão pode estar passando. */
export const respondeu = (c: Conta): boolean => c.assinatura?.situacao === 'marcada' || c.assinatura?.situacao === 'ativa';

/** O recado no alto das telas, só para quem cuida do sistema. Nulo quando não há o que resolver. */
export type NoEu = Pick<Assinatura, 'situacao' | 'atrasada_desde' | 'leitura_em' | 'cancela_em'>;
export function recadoDe(a: NoEu | null | undefined, fuso: string): { forte: string; texto: string; botao: string; some: boolean } | null {
  if (a?.situacao !== 'atrasada' && a?.situacao !== 'cancelada') return null;
  const acabou = a.situacao === 'cancelada';
  const [forte, botao] = acabou ? ['A assinatura terminou.', 'Assinar de novo'] : ['O pagamento não passou.', 'Resolver'];
  if (!a.leitura_em) return { forte, botao, texto: 'Está tudo funcionando.', some: true };
  return { forte, botao, texto: `${acabou ? 'Sem outra assinatura' : 'Se não passar antes'}, a clínica fica só para leitura em ${noDia(partes(a.leitura_em, fuso).dia)}. Nada se apaga.`, some: false };
}
