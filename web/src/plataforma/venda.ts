import { reais } from '../nucleo/dinheiro';
import contato from '../vitrine/contato.ts?raw';
import empresa from '../vitrine/empresa.json';
import { lista, plural } from '../nucleo/texto';
import type { Centavos, Id, Instante } from '../nucleo/tipos';
import { ha } from './console';
import { SISTEMAS } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import { dizParou, type Parou } from './abertura';
import { daCobranca } from './explica';

/** O que precisa estar certo para alguém comprar a Silvea pelo site sem falar com ninguém. */
export interface Venda {
  porta: { porta: 'fechada' | 'fila' | 'aberta'; teste_dias: number; plano: string; areas?: AreaId[]; parou?: Parou | null } | null;
  planos: { id: string; nome: string; preco: Centavos; pessoas: number | null; pessoa_a_mais: Centavos | null }[];
  cobranca: { ligada: boolean; teste: boolean; usada_em: Instante | null; erro: string | null } | null;
  email: { ligado: boolean; usado_em: Instante | null; erro: string | null; esperando: number } | null;
  falhando: { id: Id; nome: string; porque: string | null }[];
  /** O que o dono preencheu em Dados da Silvea. */
  dados?: Record<string, string | null> | null;
}
/** Lido como texto: importar o código do site daqui o parte em dois arquivos, e a página inicial passa do peso. */
const WHATSAPP = /WHATSAPP[^=]*= '(\d*)'/.exec(contato)?.[1] ?? '';
/** O que não mora no banco do painel: o número de conversa do site e os dados da empresa nas páginas de lei. */
export interface DoSite { conversa: string; empresa: Record<string, string | null>; /** Dá para preencher no painel. */ preenche?: boolean }
/** O que vale no site: o que o dono preencheu e, no que ficou vazio, o que veio escrito com o programa. */
export function oQueVale(v: Pick<Venda, 'dados'>): DoSite {
  const escrito: Record<string, string | null> = empresa;
  return { conversa: v.dados?.whatsapp || WHATSAPP, empresa: Object.fromEntries(Object.keys(EMPRESA).map((k) => [k, v.dados?.[k] || escrito[k] || null])), preenche: !!v.dados };
}
/** `para` impede a compra. `olha` não impede, e deixa alguém na mão. */
export type Tom = 'certo' | 'olha' | 'para';
export interface Linha { id: string; t: string; s: string; tom: Tom; ir?: { t: string; h: string } }

const EMPRESA: Record<string, string> = { razao_social: 'a razão social', cnpj: 'o CNPJ', endereco: 'o endereço', email: 'o e-mail', encarregado: 'quem cuida dos dados' };
const STRIPE = { t: 'Abrir Stripe e e-mail', h: 'provedores' };

export function confere(v: Venda, site: DoSite): Linha[] {
  const { porta, cobranca, email, planos } = v;
  const aberta = porta?.porta === 'aberta';
  const semPreco = planos.filter((p) => p.preco <= 0).map((p) => p.nome);
  const semPessoa = planos.filter((p) => p.pessoas !== null && p.pessoa_a_mais === null).map((p) => p.nome);
  const preenche = site.preenche ? { ir: { t: 'Preencher', h: 'site/dados' } } : {};
  const falta = Object.keys(site.empresa).filter((k) => !site.empresa[k]);
  const ruim = cobranca?.ligada && cobranca.erro ? daCobranca(cobranca.erro) : null;
  const l: Linha[] = [
    semPreco.length
      ? { id: 'preco', t: `${semPreco.length > 1 ? 'Os planos' : 'O plano'} ${lista(semPreco)} ${semPreco.length > 1 ? 'estão' : 'está'} sem preço`, s: 'Plano sem preço não aparece para comprar.', tom: 'para', ir: { t: 'Pôr o preço', h: 'planos' } }
      : { id: 'preco', t: 'Todos os planos têm preço', s: planos.map((p) => `${p.nome} por ${reais(p.preco)}`).join(', '), tom: 'certo', ir: { t: 'Ver os planos', h: 'planos' } },
    semPessoa.length
      ? { id: 'pessoa', t: 'Falta o preço da pessoa a mais', s: `Em ${lista(semPessoa)}, a clínica que enche o plano não consegue comprar mais uma pessoa sozinha.`, tom: 'olha', ir: { t: 'Pôr o preço', h: 'planos' } }
      : { id: 'pessoa', t: 'A pessoa a mais tem preço', s: 'Quem enche o plano compra mais uma pessoa sozinho.', tom: 'certo', ir: { t: 'Ver os planos', h: 'planos' } },
    !cobranca?.ligada
      ? { id: 'cobranca', t: 'A cobrança está desligada', s: 'Ninguém consegue pagar. Falta colar a chave do Stripe.', tom: 'para', ir: { t: 'Ligar a cobrança', h: 'provedores' } }
      : cobranca.teste
        ? { id: 'cobranca', t: 'A cobrança está em modo de teste', s: 'Nenhum dinheiro entra de verdade. Troque a chave pela que cobra.', tom: 'para', ir: STRIPE }
        : { id: 'cobranca', t: 'A cobrança está ligada', s: 'O Stripe recebe o cartão e cobra todo mês.', tom: 'certo', ir: STRIPE },
  ];
  if (cobranca?.ligada) {
    if (ruim) l.push({ id: 'responde', t: ruim.t, s: `${ruim.efeito} ${ruim.faz}`, tom: ruim.tom === 'passa' ? 'olha' : 'para', ir: ruim.ir ?? STRIPE });
    else if (cobranca.usada_em) l.push({ id: 'responde', t: 'O Stripe responde, e a chave serve', s: `A última conversa foi ${ha(cobranca.usada_em)}.`, tom: 'certo', ir: STRIPE });
    else l.push({ id: 'responde', t: 'Ninguém provou a chave do Stripe ainda', s: 'Toque em Conferir de novo para saber se ela tem todas as permissões.', tom: 'olha', ir: STRIPE });
  }
  // A porta vem por último: só se abre com o preço e a cobrança prontos.
  l.push(
    aberta && porta.parou && porta.parou !== 'sem_como_pagar'
      ? { id: 'porta', ...dizParou({ parou: porta.parou, por_dia: 0 })!, s: 'O site está recebendo só pedidos. Ela volta sozinha em até 24 horas, ou veja agora.', tom: 'para', ir: { t: 'Ver a porta', h: 'abertura' } }
      : aberta
      ? { id: 'porta', t: `A porta está aberta${porta.areas ? ` para ${lista(porta.areas.map((a) => SISTEMAS[a].nome.toLowerCase()))}` : ''}`, s: porta.teste_dias ? `Quem chega pelo site abre a clínica e usa ${plural(porta.teste_dias, 'dia', 'dias')} sem pagar.` : 'Quem chega pelo site paga e abre a clínica sozinho.', tom: 'certo', ir: { t: 'Ver a porta', h: 'abertura' } }
      : { id: 'porta', t: porta?.porta === 'fila' ? 'A porta só recebe pedidos' : 'A porta está fechada', s: porta?.porta === 'fila' ? 'Quem chega pelo site pede para entrar e espera alguém aprovar.' : 'O site não vende: só entra quem recebeu convite.', tom: 'para', ir: { t: 'Abrir a porta', h: 'abertura' } },
  );
  l.push(
    !email?.ligado
      ? { id: 'email', t: 'O e-mail está desligado', s: 'Quem compra não recebe as boas-vindas, e quem esquece a senha não recebe o link.', tom: 'olha', ir: { t: 'Ligar o e-mail', h: 'provedores' } }
      : email.erro
        ? { id: 'email', t: 'O último e-mail não saiu', s: `${email.esperando ? `${plural(email.esperando, 'mensagem espera', 'mensagens esperam')}, e a Silvea tenta de novo sozinha. ` : ''}O serviço disse: ${email.erro.replace(/\.$/, '')}.`, tom: 'olha', ir: STRIPE }
        : { id: 'email', t: 'O e-mail está saindo', s: email.usado_em ? `O último saiu ${ha(email.usado_em)}.` : 'Ligado, e ainda não mandou nenhum.', tom: 'certo', ir: STRIPE },
    site.conversa
      ? { id: 'conversa', t: 'O site tem o botão de conversar', s: 'Quem fica com dúvida fala com vocês pelo WhatsApp.', tom: 'certo' }
      : { id: 'conversa', t: 'O site está sem o botão de conversar', s: 'Falta o número de WhatsApp de quem atende.', tom: 'olha', ...preenche },
    falta.length
      ? { id: 'empresa', t: 'Faltam dados da empresa', s: `Os termos e a privacidade estão sem ${lista(falta.map((k) => EMPRESA[k] ?? k))}.`, tom: 'olha', ...preenche }
      : { id: 'empresa', t: 'Os dados da empresa estão nas páginas de lei', s: 'Razão social, CNPJ, endereço e contato.', tom: 'certo' },
  );
  if (v.falhando.length) l.push({ id: 'falhando', t: `${plural(v.falhando.length, 'clínica está', 'clínicas estão')} sem resposta do Stripe`, s: `${lista(v.falhando.slice(0, 4).map((c) => c.nome))}. ${daCobranca(v.falhando[0]!.porque).t}.`, tom: 'olha', ir: { t: 'Ver as assinaturas', h: 'assinaturas' } });
  return l;
}
/** Primeiro o que impede, depois o que deixa alguém na mão, e o certo no fim. */
export const emOrdem = (l: Linha[]): Linha[] => (['para', 'olha', 'certo'] as const).flatMap((t) => l.filter((x) => x.tom === t));
export function resume(l: Linha[]): { t: string; s: string; tom: Tom } {
  const [para, olha] = [l.filter((x) => x.tom === 'para').length, l.filter((x) => x.tom === 'olha').length];
  if (para) return { t: 'Ninguém consegue comprar sozinho ainda.', s: `${plural(para, 'coisa impede', 'coisas impedem')} a compra pelo site.`, tom: 'para' };
  if (olha) return { t: 'Dá para comprar.', s: `${plural(olha, 'coisa ainda deixa', 'coisas ainda deixam')} alguém na mão.`, tom: 'olha' };
  return { t: 'Está tudo pronto para vender.', s: 'Quem chega pelo site escolhe, paga e entra sozinho.', tom: 'certo' };
}
/** A compra parou sem ninguém ter escolhido isso: a porta está aberta e falta como pagar. Porta fechada é uma escolha. */
export const parada = (v: Venda, site: DoSite): Linha | undefined => (v.porta?.porta === 'aberta' ? confere(v, site).find((x) => x.tom === 'para') : undefined);
