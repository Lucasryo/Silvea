import type { ClinicaDaPlataforma, Plano, RegistroPlataforma, SituacaoClinica } from '../gestao/tipos';
import { pede } from '../nucleo/api';
import { LIMITES, quanto as quantoCabe, type IdLimite } from '../ligacoes/limites';
import { reais } from '../nucleo/dinheiro';
import { quanto } from './cupons';
import { diaCheio, diaCurto, MESES, partes } from '../nucleo/tempo';
import { lista, plural, primeiro, semAcento } from '../nucleo/texto';
import type { Jeito } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import { contaAlcance } from './recursos';
import { JEITO, nomeDoTipo } from './tipos';

export const FUSO = Intl.DateTimeFormat().resolvedOptions().timeZone;
/** O que acontece em cada passo, dito para quem conduz a chegada da clínica. */
export const PASSOS = ['Dados da clínica', 'Recursos escolhidos', 'Dados do sistema antigo', 'Equipe dentro', 'Primeiro dia acompanhado'];
export const SITUACAO: Record<SituacaoClinica, { t: string; tom: string }> = {
  atencao: { t: 'Pede atenção', tom: 'atencao' },
  implantacao: { t: 'Chegando', tom: '' },
  ativa: { t: 'Ativa', tom: 'feito' },
  suspensa: { t: 'Suspensa', tom: 'critico' },
  encerrada: { t: 'Encerrada', tom: '' },
};
const HOJE = (agora: number): string => partes(agora, FUSO).dia;
const dias = (de: string, ate: string): number => Math.round((Date.parse(ate) - Date.parse(de)) / 86_400_000);
/** Quando alguém da clínica usou o sistema pela última vez. */
export function usou(c: Pick<ClinicaDaPlataforma, 'usada_em'>, agora: number): string {
  if (!c.usada_em) return 'Ninguém entrou';
  const d = partes(c.usada_em, FUSO).dia;
  const n = dias(d, HOJE(agora));
  return n < 1 ? 'Hoje' : n === 1 ? 'Ontem' : `Há ${n} dias`;
}
export type Nivel = 'bem' | 'olhar' | 'mal' | 'fora';
export interface Saude { nivel: Nivel; t: string }
/**
 * O sinal mais grave primeiro, com o motivo escrito. Sai só do que a plataforma enxerga: contrato, pessoas e último uso.
 */
export function saude(c: Pick<ClinicaDaPlataforma, 'usada_em' | 'situacao' | 'desde' | 'aviso' | 'usuarios'>, ate: number | null, agora: number): Saude {
  const hoje = HOJE(agora);
  if (c.situacao === 'suspensa' || c.situacao === 'encerrada') return { nivel: 'fora', t: c.aviso ?? 'Só leitura' };
  if (c.situacao === 'atencao') return { nivel: 'mal', t: c.aviso ?? 'Marcada para acompanhar' };
  const parada = c.usada_em ? dias(partes(c.usada_em, FUSO).dia, hoje) : null;
  const casa = dias(c.desde, hoje);
  if (c.situacao === 'ativa' && parada === null) return { nivel: 'mal', t: 'Ninguém entrou ainda' };
  if (c.situacao === 'ativa' && parada! >= 4) return { nivel: 'mal', t: `Ninguém entra há ${parada} dias` };
  if (parada === null && casa >= 2) return { nivel: 'olhar', t: `Convite sem uso há ${casa} dias` };
  if (c.situacao === 'implantacao' && casa > 21) return { nivel: 'olhar', t: `Chegando há ${casa} dias` };
  // Plano de uma pessoa nasce cheio, e é assim que se quer: não pede ninguém.
  if (ate !== null && ate > 1 && c.usuarios >= ate) return { nivel: 'olhar', t: 'Plano cheio, falta lugar para mais gente' };
  if (c.situacao === 'ativa' && c.usuarios < 2 && ate !== 1) return { nivel: 'olhar', t: 'Só uma pessoa usa' };
  return { nivel: 'bem', t: parada === null ? 'Convite enviado' : 'Vai bem' };
}
const PIOR: Nivel[] = ['mal', 'olhar', 'bem', 'fora'];
export const pior = (a: Saude, b: Saude): number => PIOR.indexOf(a.nivel) - PIOR.indexOf(b.nivel);
/** O recado que a primeira pessoa da clínica recebe. Tudo que ela precisa para entrar, e nada além. */
export function convite(d: { nome: string; responsavel: string; endereco: string; email: string; senha: string; jeito?: Jeito | undefined }): string {
  return `${primeiro(d.responsavel)}, a Silvea da ${d.nome} está pronta.\n\nEntre em ${d.endereco}\nE-mail: ${d.email}\nSenha: ${d.senha}\n\nNa primeira vez, seis passos montam a sua agenda: ${d.jeito === 'sozinho' ? 'seus dados, seu horário, seu registro' : 'dados da clínica, salas, quem atende'}, preços, pacientes e o primeiro horário marcado. Dá para parar e continuar depois.\n\nAo entrar, a Silvea pede uma senha que só você sabe.`;
}
export const slugDe = (nome: string): string => semAcento(nome).replace(/^(clinica|consultorio) (?=\S)/, '').replace(/[^a-z0-9]+/g, '-').slice(0, 40).replace(/^-+|-+$/g, '');
/** O endereço das clínicas é o deste painel, sem o `painel`. */
export const enderecoDe = (slug: string): string => `${slug}.${location.host.replace(/^painel\./, '')}`;
export const linkDe = (slug: string): string => `${location.protocol}//${enderecoDe(slug)}`;
/** O que esta clínica espera da Silvea, com o lugar da ficha onde se resolve. */
export function falta(c: Pick<ClinicaDaPlataforma, 'em_dia' | 'pedidos' | 'usuarios'>, ate: number | null): { t: string; faz: string; v: 'chamados' | 'recursos' | 'limites' | 'dinheiro'; abre?: 'pessoas' | null }[] {
  const n = c.em_dia?.chamados ?? 0;
  return [
    ...(n ? [{ t: plural(n, 'chamado espera resposta', 'chamados esperam resposta'), faz: 'Ver', v: 'chamados' as const }] : []),
    ...(c.pedidos.length ? [{ t: `Pediu ${plural(c.pedidos.length, 'recurso', 'recursos')}`, faz: 'Responder', v: 'recursos' as const }] : []),
    // Plano de uma pessoa nasce cheio, e é assim que se quer.
    ...(ate !== null && ate > 1 && c.usuarios >= ate ? [{ t: 'O plano encheu: não cabe mais ninguém', faz: 'Dar lugar', v: 'limites' as const, abre: 'pessoas' as const }] : []),
  ];
}
export type Mudanca = Partial<{ plano: string; situacao: SituacaoClinica; passo: number; area: string; responsavel: string; aviso: string; telefone: string; email: string; valor: number; dia_vence: number; segue_o_plano: boolean }>;
const minuscula = (t: string): string => t.charAt(0).toLowerCase() + t.slice(1);
/** `até 5 pessoas, Estoque e o preço de antes`. */
export function ficouCom(d: NonNullable<ClinicaDaPlataforma['de_antes']>): string {
  const cabe = Object.entries(d.limites).map(([k, n]) => (n === null ? `${minuscula(LIMITES[k as IdLimite].t)} sem limite` : `até ${quantoCabe(k as IdLimite, n)}`));
  return lista([...cabe, ...d.leva, ...(d.valor ? ['o preço de antes'] : [])]);
}
/** Grava uma mudança na clínica e deixa o Desfazer, quando há `volta`. Falso quando o servidor recusou. */
export type Vai = (m: Mudanca, texto: string, volta: Mudanca | null) => Promise<boolean>;
export const muda = (c: ClinicaDaPlataforma, m: Mudanca): Promise<ClinicaDaPlataforma> => pede('PATCH', `/plataforma/clinicas/${c.id}`, { versao: c.versao, ...m }, { repete: false });

interface Foto { plano?: string; situacao?: SituacaoClinica; passo?: number; aviso?: string | null; valor?: number | null; dia_vence?: number; assinatura?: string; cobra?: number | null; de_antes?: unknown }
/** Quem fez. A clínica que se abriu sozinha não tem ninguém da Silvea por trás. */
export const quemFez = (r: Pick<RegistroPlataforma, 'quem' | 'acao'>): string => r.quem ?? (['abriu_clinica', 'trocou_plano', 'digitou_cupom'].includes(r.acao) ? 'A própria clínica' : 'O servidor');
/** O que cada registro conta. A mudança de contrato diz só o que mudou. */
export function conta(r: RegistroPlataforma, planos: Plano[]): string {
  const d = (r.detalhe ?? {}) as { slug?: string; plano?: string; de?: Foto; para?: Foto };
  const x = (r.detalhe ?? {}) as Record<string, unknown> & { nome?: string; texto?: string };
  const plano = (id?: string): string => planos.find((p) => p.id === id)?.nome ?? id ?? '';
  if (r.acao === 'entrou') return 'entrou na plataforma';
  if (r.acao === 'saiu') return 'saiu da plataforma';
  if (r.acao === 'criou_clinica') return `criou a clínica${x.areas ? `, de ${nomeDoTipo(x.areas as AreaId[]).toLowerCase()}` : ''}, no plano ${plano(d.plano)}`;
  if (r.acao === 'abriu_clinica') return `se abriu ${x.convite ? 'pelo convite' : 'sem convite'}${x.areas ? `, de ${nomeDoTipo(x.areas as AreaId[]).toLowerCase()}` : ''}`;
  if (r.acao === 'mudou_areas') {
    const [de, para] = [x.de, x.para].map((a) => nomeDoTipo(a as AreaId[]).toLowerCase());
    const jeito = x.jeito && x.jeito !== x.jeito_de ? `disse que ela trabalha ${JEITO[x.jeito as Jeito].t.toLowerCase()}` : '';
    return lista([de !== para && `trocou o sistema de ${de} para ${para}`, jeito].filter((t): t is string => !!t)) || `confirmou o sistema de ${para}`;
  }
  if (r.acao === 'trocou_senha_inicial') return 'sorteou outra senha inicial';
  if (r.acao === 'ligou_fator') return 'ligou o código no celular';
  if (r.acao === 'entrou_com_reserva') return 'entrou com um código de reserva';
  if (r.acao === 'mudou_recurso') return contaAlcance(x);
  if (r.acao === 'mudou_recurso_da_clinica') {
    const junto = x.juntos as string[];
    const nome = lista([x.nome!, ...junto]);
    return x.para === 'fora' ? `tirou ${nome}` : x.para === 'plano' ? `deixou ${nome} como o plano manda` : x.ate ? `emprestou ${nome} até ${diaCurto(x.ate as string)}` : `deu ${nome}`;
  }
  if (r.acao === 'mudou_plano') {
    const p = x.preco as { de: number | null; para: number };
    const [saiu, entrou] = [x.saiu as string[], x.entrou as string[]];
    if (x.criou) return `criou o plano ${x.nome}, a ${reais(p.para)} por mês`;
    const ate = x.ate as { de: number | null; para: number | null } | undefined;
    const cabe = (n: number | null): string => (n === null ? 'sem limite de pessoas' : `até ${plural(n, 'pessoa', 'pessoas')}`);
    const m = [p.de !== p.para && `o preço de ${reais(p.de!)} para ${reais(p.para)}`, ate && ate.de !== ate.para && `de ${cabe(ate.de)} para ${cabe(ate.para)}`, x.site === true && 'o que o site diz dele', entrou.length && `ganhou ${lista(entrou)}`, saiu.length && `perdeu ${lista(saiu)}`].filter((t): t is string => !!t);
    return `mudou o plano ${x.nome}${m.length ? `: ${lista(m)}` : ''}`;
  }
  if (r.acao === 'marcou_mensalidade') {
    const mes = MESES[Number((x.mes as string).slice(5, 7)) - 1];
    return x.situacao === 'paga' ? `recebeu ${reais(x.valor as number)} de ${mes}${x.como ? `, ${x.como}` : ''}` : x.situacao === 'perdoada' ? `perdoou a mensalidade de ${mes}` : `reabriu a mensalidade de ${mes}`;
  }
  if (r.acao === 'anotou') return `anotou: ${x.texto}`;
  if (r.acao === 'avisou') return `avisou ${r.clinica ? 'a clínica' : 'todas as clínicas'}: ${x.texto}`;
  if (r.acao === 'recolheu_aviso') return `recolheu o aviso: ${x.texto}`;
  if (r.acao === 'pos_pessoa') return `pôs ${x.nome} na equipe Silvea${x.papel ? `, em ${NOME_DO_PAPEL[x.papel as string]}` : ''}`;
  if (r.acao === 'cortou_pessoa') return `tirou o acesso de ${x.nome}`;
  if (r.acao === 'voltou_pessoa') return `devolveu o acesso de ${x.nome}`;
  if (r.acao === 'mudou_contrato' && d.de && d.para) {
    const { de, para } = d as { de: Foto; para: Foto };
    const m: string[] = [];
    if (de.situacao !== para.situacao) m.push(`passou de ${SITUACAO[de.situacao!].t.toLowerCase()} para ${SITUACAO[para.situacao!].t.toLowerCase()}`);
    if (de.plano !== para.plano) m.push(`trocou o plano ${plano(de.plano)} por ${plano(para.plano)}`);
    if (de.passo !== para.passo && de.situacao === para.situacao) m.push(`foi para o passo ${para.passo}, ${PASSOS[para.passo! - 1]!.toLowerCase()}`);
    if (de.valor !== para.valor) m.push(para.valor == null ? 'voltou ao preço do plano' : `combinou ${reais(para.valor)} por mês`);
    if (de.de_antes && !para.de_antes && de.plano === para.plano) m.push('passou para o plano como ele está');
    if (de.dia_vence !== para.dia_vence && para.dia_vence) m.push(`mudou o vencimento para o dia ${para.dia_vence}`);
    if (!m.length) m.push(de.aviso !== para.aviso ? 'mudou o aviso' : 'mudou o cadastro');
    return lista(m);
  }
  if (r.acao === 'subiu_versao') return `pôs no ar a versão ${String(x.versao).slice(0, 12)}`;
  return daCasa(r.acao, x) ?? r.acao.replaceAll('_', ' ');
}
const LIDAS: Record<string, string> = { metricas: 'medidas', auditoria: 'auditoria', erros: 'erros', clinicas: 'clínicas' };
const PLANILHA: Record<string, string> = { auditoria: 'a auditoria', registros: 'os registros', uso: 'o uso das clínicas' };
const NOME_DO_PAPEL: Record<string, string> = { dono: 'dono', operacao: 'operação', atendimento: 'atendimento', financeiro: 'financeiro', leitura: 'leitura' };
const ETAPAS: Record<string, string> = { dados: 'dados da clínica', modulos: 'recursos escolhidos', migracao: 'dados do sistema antigo', equipe: 'equipe dentro', primeiro_dia: 'primeiro dia acompanhado' };
function contaChegada(x: Record<string, unknown>): string {
  const [de, para] = [x.de, x.para] as { etapa?: string; quem?: string | null }[];
  if (de?.quem !== para?.quem) return para?.quem ? `pôs ${para.quem} para cuidar da chegada` : 'deixou a chegada sem ninguém cuidando';
  return `levou a chegada para ${ETAPAS[para?.etapa ?? ''] ?? 'outra etapa'}`;
}
const DA_ASSINATURA: Record<string, string> = { espera: 'à espera do primeiro pagamento', marcada: 'marcada para o fim do teste', ativa: 'em dia', atrasada: 'atrasada', cancelada: 'terminada' };
/** O que o Stripe disse, e o que isso mudou na clínica. Vem a situação sozinha ou a foto do contrato antes e depois. */
function mudouAssinatura(antes: unknown, depois: unknown): string {
  const [de, para] = [antes, depois].map((v): Foto => (typeof v === 'string' ? { assinatura: v } : ((v as Foto | null) ?? {})));
  const nome = (f: Foto | undefined): string => DA_ASSINATURA[f?.assinatura ?? ''] ?? 'sem assinatura';
  const frases = [
    de?.assinatura !== para?.assinatura && `viu a assinatura mudar: era ${nome(de)}, agora está ${nome(para)}`,
    de?.situacao === 'suspensa' && para?.situacao === 'ativa' && 'devolveu a clínica, porque o pagamento entrou',
    de?.assinatura === para?.assinatura && para?.cobra != null && de?.cobra !== para.cobra && `viu a assinatura passar a ${reais(para.cobra)}`,
  ].filter(Boolean);
  return frases.length ? frases.join(', e ') : 'acertou o contrato com o que o Stripe disse';
}
interface Pago { plano: string; a_mais: number; valor: number }
interface Troca { de: Pago; para: Pago; em: string | null }
/** A clínica trocou sozinha, em Meu plano. Descer só vale na próxima cobrança, e a frase diz o dia. */
function trocouPlano({ de, para, em }: Troca): string {
  const gente = (n: number): string => plural(n, 'pessoa a mais', 'pessoas a mais');
  const com = (p: Pago): string => p.plano + (p.a_mais ? ` com ${gente(p.a_mais)}` : '');
  const [marcou, trocou] = [`marcou para ${em && diaCurto(em)}`, em ? 'trocar' : 'trocou'];
  const o_que = de.plano === para.plano ? `${em ? 'passar' : 'passou'} de ${de.a_mais || 'nenhuma'} para ${para.a_mais ? gente(para.a_mais) : 'nenhuma pessoa a mais'} no plano ${para.plano}` : `${trocou} o plano ${com(de)} por ${com(para)}`;
  return `${em ? `${marcou} ` : ''}${o_que}, de ${reais(de.valor)} para ${reais(para.valor)} por mês`;
}
/** O que a equipe faz para cuidar do sistema: erros, alertas, chaves, papéis e o que saiu daqui. */
function daCasa(acao: string, x: Record<string, unknown>): string | null {
  const [nome, titulo] = [String(x.nome ?? ''), String(x.titulo ?? '')];
  switch (acao) {
    case 'mudou_papel': return `passou ${nome} de ${NOME_DO_PAPEL[x.de as string]} para ${NOME_DO_PAPEL[x.para as string]}`;
    case 'exportou': return `baixou ${PLANILHA[x.o_que as string] ?? 'uma planilha'}, com ${plural(x.linhas as number, 'linha', 'linhas')}`;
    case 'conferiu_registro': return `${x.certo === null ? 'devolveu para a fila' : x.certo ? 'conferiu' : 'marcou que não confere'} o registro de ${nome}, ${x.registro}`;
    case 'cancelou_espera': return `parou a espera de ${nome} por um PIN novo`;
    case 'encerrou_sessao': return `encerrou a sessão de ${nome}`;
    case 'encerrou_outras': return `saiu de ${plural(x.quantas as number, 'outro lugar', 'outros lugares')}`;
    case 'criou_chave': return `criou a chave ${nome}, que lê ${lista((x.alcance as string[]).map((a) => LIDAS[a] ?? a))}`;
    case 'cortou_chave': return `cortou a chave ${nome}`;
    case 'resolveu_erro': return `resolveu o erro ${titulo}${x.na_proxima ? ', na próxima versão' : ''}`;
    case 'ignorou_erro': return `ignorou o erro ${titulo}`;
    case 'reabriu_erro': return `abriu de novo o erro ${titulo}`;
    case 'assumiu_erro': return `pegou o erro ${titulo}`;
    case 'largou_erro': return `largou o erro ${titulo}`;
    case 'abriu_incidente': return `abriu o incidente ${titulo}${x.publico ? ' e contou às clínicas' : ''}`;
    case 'assumiu_incidente': return `assumiu o incidente ${titulo}`;
    case 'viu_incidente': return `viu o incidente ${titulo}`;
    case 'largou_incidente': return `largou o incidente ${titulo}`;
    case 'publicou_incidente': return `pôs na página de situação o incidente ${titulo}`;
    case 'recolheu_incidente': return `tirou da página de situação o incidente ${titulo}`;
    case 'anotou_incidente': return x.situacao === 'resolvido' ? `deu por resolvido o incidente ${titulo}` : `escreveu no incidente ${titulo}: ${x.texto}`;
    case 'pos_canal': return `ligou o canal ${nome}`;
    case 'tirou_canal': return `tirou o canal ${nome}`;
    case 'mudou_canal': return x.ativo === false ? `parou o canal ${nome}` : x.ativo ? `voltou a usar o canal ${nome}` : `mudou o que o canal ${nome} recebe`;
    case 'mudou_regra': {
      const s = x.silencio_min as number | null;
      if (s != null) return s ? `calou a regra ${nome} por ${s < 1440 ? plural(s / 60, 'hora', 'horas') : plural(s / 1440, 'dia', 'dias')}` : `voltou a avisar da regra ${nome}`;
      if (x.ligada != null) return `${x.ligada ? 'ligou' : 'desligou'} a regra ${nome}`;
      const l = x.limite as number;
      return l < 0 ? `voltou a regra ${nome} ao padrão` : `mudou a regra ${nome} para ${l}${x.unidade === '%' ? '%' : ` ${x.unidade}`}`;
    }
    case 'deu_desconto': return `deu ${reais(x.valor as number)} de desconto por mês, até ${diaCheio(x.ate as string)}: ${x.motivo}`;
    case 'tirou_desconto': return `tirou o desconto de ${reais(x.valor as number)}`;
    case 'criou_cupom': return `criou o cupom ${x.codigo}, ${quanto(x as never)}`;
    case 'mudou_cupom': return `${{ parou: 'parou', voltou: 'voltou a aceitar' }[x.faz as string] ?? 'mudou'} o cupom ${x.codigo}`;
    case 'digitou_cupom': return `usou o cupom ${x.codigo}, ${x.onde === 'abertura' ? 'ao abrir a clínica' : 'em Meu plano'}`;
    case 'acabou_desconto': return `viu o desconto acabar: a mensalidade passou de ${reais(x.de as number)} para ${reais(x.para as number)}`;
    case 'mudou_banner': return `${x.ligado ? 'pôs no site' : 'desligou'} ${x.lugar === 'faixa' ? 'a faixa' : 'a janela de entrada'}${x.ligado ? `: ${x.titulo}` : ' do site'}`;
    case 'pos_gasto': return `lançou o gasto ${nome}, ${reais(x.valor as number)}`;
    case 'mudou_gasto': return `mudou o gasto ${nome}`;
    case 'tirou_gasto': return `${x.parou ? 'parou de contar' : 'tirou'} o gasto ${nome}`;
    case 'criou_convite': return `criou o convite de ${x.para}`;
    case 'cortou_convite': return `cortou o convite de ${x.para}`;
    case 'aprovou_pedido': return `aprovou o pedido de ${x.para}`;
    case 'recusou_pedido': return `recusou o pedido de ${x.para}`;
    case 'mudou_porta': return { fechada: 'fechou a abertura sem convite', fila: 'passou a receber pedidos de abertura', aberta: 'abriu a porta para clínicas sem convite' }[x.para as string] ?? 'mudou a porta da abertura';
    case 'mudou_teste': return { estender: `deu mais ${x.dias} dias de teste`, avisei: 'avisou a clínica do fim do teste', cliente: 'transformou o teste em contrato', leitura: 'deixou a clínica só para leitura, no fim do teste' }[x.faz as string] ?? 'mudou o teste';
    case 'mudou_chegada': return contaChegada(x);
    case 'mudou_chamado': return `mudou o chamado ${x.n}`;
    case 'respondeu_chamado': return `respondeu o chamado ${x.n}`;
    case 'anotou_chamado': return `anotou no chamado ${x.n}`;
    case 'pos_tarefa': return `anotou a tarefa: ${x.texto}`;
    case 'mudou_tarefa': return `${x.feita === true ? 'terminou' : x.feita === false ? 'abriu de novo' : 'mudou'} a tarefa: ${x.texto}`;
    case 'tirou_tarefa': return `tirou a tarefa: ${x.texto}`;
    case 'mudou_dados': return `mudou os dados da Silvea no site: ${lista((x.quais as string[]).map((q) => ({ razao_social: 'razão social', cnpj: 'CNPJ', endereco: 'endereço', email: 'e-mail', encarregado: 'encarregado', whatsapp: 'WhatsApp' })[q] ?? q))}`;
    case 'mudou_planos_do_site': return `deixou no site ${lista(x.para as string[])}${x.destaque ? `, com o ${x.destaque} em destaque` : ''}`;
    case 'mudou_limites_do_plano': return `mudou os limites do plano ${nome}`;
    case 'mudou_limites_da_clinica': return 'combinou outros limites com a clínica';
    case 'parou_ligacao': return `parou ${nome} em todas as clínicas: ${x.motivo}`;
    case 'voltou_ligacao': return `voltou ${nome} em todas as clínicas`;
    case 'mudou_provedor': return `${x.ligado ? 'mudou' : 'desligou'} ${x.qual === 'cobranca' ? 'a cobrança' : String(x.qual).startsWith('nuvem-') ? 'a credencial de certificado em nuvem' : 'o correio'} da Silvea`;
    case 'mexeu_assinatura': {
      const [de, para] = [x.de, x.para] as (number | null | undefined)[];
      if (x.faz === 'leitura') return `marcou para ficar só para leitura, se não pagar${x.aviso ? `: ${x.aviso}` : ''}`;
      if (x.faz === 'devolve') return `parou de cobrar e pediu a devolução de ${reais(x.valor as number)}: ${x.motivo}`;
      if (x.faz === 'mantem') return 'desistiu do aumento, e o preço fica como está';
      if (x.faz === 'visto') return x.olhar === 'encerrada' ? 'viu o pagamento que entrou depois de encerrada' : x.olhar === 'parte' ? 'viu a parte devolvida de uma mensalidade, e a cobrança segue' : 'viu a mensalidade devolvida, e a cobrança segue';
      if (x.faz === 'valor') return `passou a cobrar ${para == null ? 'o valor do contrato' : reais(para)}${de == null ? '' : `, no lugar de ${reais(de)}`}`;
      return x.faz === 'desiste' ? 'desistiu de deixar só para leitura' : x.faz === 'cancela' ? 'parou de cobrar a assinatura' : 'conferiu a assinatura';
    }
    case 'marcou_aumento': return `marcou o preço para passar de ${reais(x.de as number)} a ${reais(x.para as number)}, a partir de ${diaCurto(x.em as string)}`;
    case 'preco_subiu': return `passou o preço de ${reais(x.de as number)} para ${reais(x.para as number)}, depois dos 30 dias de aviso`;
    case 'parou_para_devolver': return 'parou de cobrar, antes de devolver';
    case 'parou_encerrada': return 'parou de cobrar, porque a clínica está encerrada';
    case 'parou_por_devolucao': return 'parou de cobrar, porque a mensalidade foi devolvida inteira';
    case 'devolveu': return `devolveu ${reais(x.valor as number)} no cartão`;
    case 'nao_devolveu': return `não conseguiu devolver ${reais(x.valor as number)}: ${x.porque}`;
    case 'trocou_email_da_compra': return `trocou o e-mail da compra de ${x.de} para ${x.para}: ${x.motivo}`;
    case 'escreveu_nota': return `${x.cancelada ? 'marcou como cancelada' : x.para ? 'escreveu' : 'tirou'} a nota ${x.para ?? x.de}, de ${MESES[Number((x.mes as string).slice(5, 7)) - 1]}`;
    case 'soltou_endereco': return `soltou o endereço ${x.slug}, de uma clínica que nunca pagou`;
    case 'apagou_interesse': return 'tirou um e-mail da lista de quem espera abrir';
    case 'trocou_plano': return trocouPlano(x as unknown as Troca);
    case 'assinatura_mudou': return mudouAssinatura(x.de, x.para);
    default: return null;
  }
}
/** Quem está no ar paga; quem está chegando, ainda não. */
/** Se a clínica está em dia, em poucas palavras. O mês velho fala mais alto do que o de agora. */
export function pagou(c: Pick<ClinicaDaPlataforma, 'em_dia'>, hoje: string): { t: string; tom: '' | 'feito' | 'atencao' | 'critico' } {
  const { mes, antes, sozinha, recusou } = c.em_dia ?? {};
  const tarde = mes?.situacao === 'aberta' ? dias(mes.vence, hoje) : 0;
  if (antes) {
    const n = antes.meses + (tarde > 0 ? 1 : 0);
    return { t: `Deve ${plural(n, 'mês', 'meses')}, desde ${diaCurto(antes.desde)}`, tom: 'critico' };
  }
  if (recusou) return { t: 'O cartão não passou', tom: 'critico' };
  if (!mes) return { t: 'Ainda não paga', tom: '' };
  if (mes.situacao === 'paga') return { t: mes.em ? `Pagou em ${diaCurto(mes.em)}` : 'Pagou este mês', tom: 'feito' };
  if (mes.situacao === 'perdoada') return { t: 'Mês perdoado', tom: '' };
  // Quem paga no cartão é cobrado no dia do Stripe, que pode vir depois do dia do contrato: não é atraso.
  if (sozinha) return { t: 'No cartão, ainda não cobrou', tom: '' };
  if (tarde > 0) return { t: `Atrasada há ${plural(tarde, 'dia', 'dias')}`, tom: 'critico' };
  return { t: tarde === 0 ? 'Vence hoje' : `Vence em ${diaCurto(mes.vence)}`, tom: '' };
}
export const paga = (c: Pick<ClinicaDaPlataforma, 'situacao'>): boolean => c.situacao === 'ativa' || c.situacao === 'atencao';
/** Quantas pessoas cabem na clínica: o que o servidor conta, com o combinado só com ela. Sem essa conta, as do plano e as que ela comprou a mais. Nulo é sem limite. */
export function cabem(c: { a_mais?: number; cabem?: number | null }, ate: number | null | undefined): number | null {
  if (c.cabem !== undefined) return c.cabem;
  return ate == null ? null : ate + (c.a_mais ?? 0);
}
/** O que ela paga por mês hoje: o combinado, ou o preço do plano, mais as pessoas que comprou, menos o desconto que ainda vale. É a mesma conta da Receita. */
/** O que acontece se ela for para outro plano, dito antes de valer: o preço, quantas pessoas cabem, os recursos e o cartão. */
/** Quantos recursos saem e entram na troca. O que ela guardou do plano de antes (`leva`) ela usa hoje, e a troca não leva junto. */
export function trocaDeRecursos(de: Plano, para: Plano, leva: string[] = []): { menos: number; mais: number } {
  const sem = de.fora.filter((m) => !leva.includes(m));
  return { menos: para.fora.filter((m) => !sem.includes(m)).length, mais: sem.filter((m) => !para.fora.includes(m)).length };
}
export function mudaPlano(c: ClinicaDaPlataforma, planos: Plano[], id: string): { nome: string; linhas: string[] } | null {
  const [de, para] = [planos.find((p) => p.id === c.plano.id), planos.find((p) => p.id === id)];
  if (!de || !para) return null;
  // O que ela guardou de quando o plano mudou fica para trás na troca. Só o combinado com ela vai junto.
  const valor = c.de_antes?.valor ? null : c.valor;
  const [antes, depois] = [precoReal(c, planos), precoReal({ ...c, valor, plano: para }, planos)];
  // O combinado só com ela vence o plano, e continua valendo na troca.
  const pelo = (p: Plano): number | null => cabem({ a_mais: c.a_mais }, p.usuarios_ate);
  const cabe = c.cabem !== undefined && c.cabem !== pelo(de) && c.de_antes?.limites.pessoas === undefined ? c.cabem : pelo(para);
  const { menos, mais } = trocaDeRecursos(de, para, c.de_antes?.leva_ids);
  return { nome: para.nome, linhas: [
    antes === depois ? (valor === null ? `Continua pagando ${reais(antes)} por mês.` : `Continua pagando ${reais(antes)} por mês, porque o valor é combinado.`) : `Passa de ${reais(antes)} para ${reais(depois)} por mês.`,
    cabe === null ? 'Fica sem limite de pessoas.' : `${cabe === 1 ? 'Cabe uma pessoa' : `Cabem ${cabe} pessoas`}, e ${plural(c.usuarios, 'usa', 'usam')} hoje.`,
    menos ? `Deixa de usar ${plural(menos, 'recurso', 'recursos')}. O que já está escrito continua lá, para ler.` : '',
    mais ? `Ganha ${plural(mais, 'recurso', 'recursos')}.` : '',
    c.em_dia?.sozinha && antes !== depois ? 'O cartão continua cobrando o valor antigo até você acertar em Assinaturas.' : '',
  ].filter(Boolean) };
}
export const precoReal = (c: Pick<ClinicaDaPlataforma, 'valor' | 'plano' | 'desconto' | 'a_mais_valor'>, planos: Plano[]): number => Math.max(0, (c.valor ?? planos.find((p) => p.id === c.plano.id)?.preco ?? 0) + c.a_mais_valor - (c.desconto?.valor ?? 0));
export const precoDe = (p: Plano | undefined): string => (p ? `${reais(p.preco)} por mês` : '');
/** O menor plano à venda em que tanta gente fica folgada. A ordem da lista é a do site, que pode ser outra. */
export const ondeCabe = (planos: Plano[], pessoas: number): Plano | undefined => planos.filter((p) => p.no_site && (p.usuarios_ate === null || p.usuarios_ate > pessoas * 1.25)).sort((a, b) => (a.usuarios_ate ?? Infinity) - (b.usuarios_ate ?? Infinity))[0];
