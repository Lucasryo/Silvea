import { reais } from '../nucleo/dinheiro';
import { MESES, partes } from '../nucleo/tempo';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

/** O que a clínica assina da Silvea, como o servidor conta em `GET /assinatura`. Do cartão, só os quatro últimos números. */
export type SituacaoAssinatura = 'marcada' | 'ativa' | 'atrasada' | 'cancelada';
export interface Assinatura {
  situacao: SituacaoAssinatura; plano: { id: string; nome: string }; valor: Centavos; como: 'cartao' | 'boleto' | null; final: string | null;
  cobra_em: Dia | null; pago_ate: Dia | null; cancela_em: Dia | null; atrasada_desde: Dia | null; leitura_em: Instante | null; versao: number;
}
export interface PlanoParaAssinar { id: string; nome: string; valor: Centavos; ate: number | null; cabe: boolean }
export interface Cobranca { id: Id; valor: Centavos; situacao: 'aberta' | 'paga' | 'devolvida' | 'contestada' | 'perdida'; de: Dia; ate: Dia; paga_em: Dia | null; ver: string | null }
export interface Conta {
  ligada: boolean; so_leitura: boolean; teste: { ate: Dia; dias: number } | null; plano: { id: string; nome: string } | null; pessoas: number;
  assinatura: Assinatura | null; planos: PlanoParaAssinar[]; comeca_em: Dia | null; abertas: boolean; faturas: Cobranca[]; termos: { versao: Dia; partes: [string, string][] };
}

/** `13 de janeiro`. As datas daqui estão sempre a poucas semanas: o ano só faria barulho. */
export const noDia = (d: Dia): string => `${Number(d.slice(8)) === 1 ? '1º' : Number(d.slice(8))} de ${MESES[Number(d.slice(5, 7)) - 1]}`;
/** A primeira cobrança que o cartão recusou: ela continua aberta, e é por ela que se tenta de novo. */
export const pendente = (c: Conta): Cobranca | undefined => (c.assinatura ? undefined : c.faturas.find((f) => f.situacao === 'aberta'));
/** Quem ainda não assina, ou já terminou, escolhe um plano. Com a primeira cobrança aberta, não: seria cobrar duas vezes. */
export const escolhe = (c: Conta): boolean => c.ligada && (!c.assinatura || c.assinatura.situacao === 'cancelada') && !pendente(c);
/** O plano de hoje já vem marcado. Se a equipe não cabe nele, o primeiro em que cabe. */
export const planoDeSaida = (c: Conta): string | null => (c.planos.find((p) => p.id === c.plano?.id && p.cabe) ?? c.planos.find((p) => p.cabe))?.id ?? null;
export const porQueNao = (p: PlanoParaAssinar, pessoas: number): string => `Não cabe: a clínica tem ${pessoas} pessoas, e ele leva ${p.ate === 1 ? 'uma' : `até ${p.ate}`}`;
export const leva = (p: PlanoParaAssinar): string => (p.ate === null ? 'Pessoas sem limite' : p.ate === 1 ? 'Uma pessoa' : `Até ${p.ate} pessoas`);
export const comoPaga = (a: Assinatura): string => (a.como === 'cartao' ? `Cartão${a.final ? ` com final ${a.final}` : ''}` : '');

export interface Dita { frase: string; resto: string; pede: boolean }
/** A situação em uma frase, e o que vem depois dela. Nunca diz que pagou antes de o servidor dizer. */
export function situa(c: Conta, hoje: Dia, fuso: string): Dita {
  const s = c.assinatura;
  const d = (frase: string, resto: string, pede = false): Dita => ({ frase, resto, pede });
  const leitura = s?.leitura_em ? `Se o pagamento não passar antes, a clínica fica só para leitura em ${noDia(partes(s.leitura_em, fuso).dia)}. Nada se apaga.` : '';
  const desde = (liga: string): string => (s?.atrasada_desde ? ` ${liga} ${noDia(s.atrasada_desde)}` : '');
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
  const preco = `${s.plano.nome}, ${reais(s.valor)} por mês.`;
  if (s.situacao === 'atrasada')
    return d(`O pagamento${desde('de')} não passou.`, leitura || 'Está tudo funcionando. Dá para trocar o cartão ou tentar de novo na página do pagamento.', true);
  if (s.situacao === 'cancelada') return d(`A assinatura terminou${desde('em')}.`, leitura || 'Está tudo funcionando. Para continuar, é só assinar de novo.', true);
  if (s.cancela_em) return d(`Cancelada, vale até ${noDia(s.cancela_em)}.`, 'Até lá, tudo continua funcionando, e nada mais é cobrado.');
  if (s.situacao === 'marcada') return d(preco, s.cobra_em ? `A primeira cobrança é em ${noDia(s.cobra_em)}. Até lá, é teste.` : 'Até a primeira cobrança, é teste.');
  return d(preco, s.cobra_em ? `Próxima cobrança em ${noDia(s.cobra_em)}.` : '');
}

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
