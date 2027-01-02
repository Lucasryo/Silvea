import { naFala, pal } from '../areas/palavras.svelte';
import { diaFalado, horaDe, partes } from '../nucleo/tempo';
import { lista, plural } from '../nucleo/texto';
import type { Dia, Id, Instante } from '../nucleo/tipos';

export type EstadoLigacao = 'ligada' | 'desligada' | 'com_problema' | 'espera_contrato';
export interface Precisa { campo: string; nome: string; ajuda: string; segredo: boolean }
export interface Ligacao {
  id: string; nome: string; texto: string; grupo: string; estado: EstadoLigacao;
  saude: { certas: number; erradas: number; ultima_em: Instante | null; ultimo_erro: string | null } | null;
  precisa: Precisa[]; final: string | null; versao: number;
  campos?: Record<string, string | null>; finais?: Record<string, string>;
  /** A Silvea parou esta em todas as clínicas, e por quê. */
  parada?: string | null;
}
export interface Teste { certo: boolean; texto: string; passos: { nome: string; certo: boolean; texto: string }[] }
export interface Chave { id: Id; nome: string; comeco: string; alcance: string[]; quem: string; /** Saiu da equipe quem responde por ela: está parada. */ quem_ativo?: boolean; criada_em: Instante; expira_em: Instante; usada_em: Instante | null; usos_hoje: number; cortada_em: Instante | null; versao: number; chave?: string | null }
export interface AvisoFora {
  id: Id; nome: string; endereco: string; eventos: string[]; leva_contato: boolean; ativo: boolean; desligado_porque: string | null; falhando_desde: Instante | null;
  antigo_ate: Instante | null; quem: string; criado_em: Instante; certas: number; erradas: number; esperando: number; versao: number; segredo?: string | null;
}
export type SituacaoPassou = 'certa' | 'errada' | 'espera' | 'retirada';
export interface EntregaFora { id: Id; quando: Instante; tipo: string; o_que: string; situacao: SituacaoPassou; status: number | null; ms: number | null; tentativa: number; erro: string | null; proxima_em: Instante | null }
export interface Passou { id: Id; quando: Instante; ligacao: string; sentido: 'saiu' | 'entrou'; o_que: string; situacao: SituacaoPassou; status: number | null; ms: number | null; tentativa?: number; erro: string | null; proxima_em?: Instante | null }
export interface CalendarioFora { id: Id; profissional_id: Id | null; profissional: string | null; mostra: 'ocupado' | 'iniciais'; quem: string; /** Saiu da equipe quem responde por ele: está parado. */ quem_ativo?: boolean; criado_em: Instante; lido_em: Instante | null; versao: number; endereco?: string | null }

/** O que cada ligação leva e o que ela nunca leva. A pessoa lê isto antes de ligar, e não num contrato. */
const LEVA: Record<string, { sai: string; nunca: string }> = {
  chaves: { sai: 'Só o que você marcar em cada chave: horários, cadastro, dinheiro recebido ou notas.', nunca: 'Prontuário, receita, exame e o texto que o paciente escreveu.' },
  avisos: { sai: 'O número do registro e o que mudou. Nome e telefone, só se você marcar.', nunca: 'Motivo da consulta, prontuário, receita e exame.' },
  calendario: { sai: 'Dia, hora e a palavra Ocupado. Ou as iniciais, se você preferir.', nunca: 'Nome inteiro, telefone e motivo da consulta.' },
  whatsapp_oficial: { sai: 'A mensagem que a clínica manda e o telefone de quem recebe.', nunca: 'Prontuário, receita e exame.' },
  botao_no_site: { sai: 'Os horários livres, os mesmos do link que a recepção manda.', nunca: 'Quem está marcado, e se a pessoa já é paciente.' },
  ia: { sai: 'Só o que você marcar em cada IA. Nome e telefone passam pela empresa que faz a IA.', nunca: 'Prontuário, receita, exame, anotação e o texto que o paciente escreveu.' },
  banco: { sai: 'Só a pergunta: o que entrou por Pix. Quem responde é o seu banco.', nunca: 'Dinheiro. A Silvea não manda, não devolve e não vê o saldo. Nome de paciente também não vai.' },
  automacao: { sai: 'O que a chave e o aviso deixarem.', nunca: 'Prontuário, receita e exame.' },
};
const naDaCasa = (t: string): string => naFala(pal.receita ? t : t.replace('receita', 'documento'));
export function levaDe(id: string): { sai: string; nunca: string } {
  const l = LEVA[id] ?? { sai: 'Só o que está escrito acima.', nunca: 'Prontuário, receita e exame.' };
  return { sai: naDaCasa(l.sai), nunca: naDaCasa(l.nunca) };
}
export const GRUPOS: Record<string, string> = { mensagens: 'Mensagens', dinheiro: 'Dinheiro', agenda: 'Agenda', site: 'Site', automacao: 'Automação', dados: 'Dados' };
export const ESTADOS: Record<EstadoLigacao, string> = { ligada: 'Ligada', desligada: 'Desligada', com_problema: 'Com problema', espera_contrato: 'Ainda não dá' };

/**
 * As receitas do n8n, Make e Zapier usam as chaves e os avisos, e o servidor empresta a saúde deles. Ninguém ligou isto: não
 * conta como funcionando, nem repete as falhas de outra ligação.
 */
export const propria = (x: Ligacao): Ligacao => (x.id === 'automacao' && !x.parada && x.estado !== 'espera_contrato' ? { ...x, estado: 'desligada', saude: null } : x);
/** Ligada vem primeiro, e a que tem problema antes de todas. */
export function separa(todas: Ligacao[]): { ligadas: Ligacao[]; paraLigar: { t: string; v: Ligacao[] }[]; esperam: Ligacao[] } {
  const l = todas.map(propria);
  const livres = l.filter((x) => x.estado === 'desligada');
  const grupos = [...new Set(livres.map((x) => x.grupo))];
  return {
    ligadas: l.filter((x) => x.estado === 'com_problema' || x.estado === 'ligada').sort((a, b) => Number(b.estado === 'com_problema') - Number(a.estado === 'com_problema')),
    paraLigar: grupos.map((g) => ({ t: GRUPOS[g] ?? 'Outras', v: livres.filter((x) => x.grupo === g) })),
    esperam: l.filter((x) => x.estado === 'espera_contrato'),
  };
}
/** A saúde de uma ligação numa frase. */
export function saudeDe(l: Pick<Ligacao, 'estado' | 'saude'> & { id?: string }, quando: (t: Instante) => string): string {
  const s = l.saude;
  if (s && l.id === 'banco') return `${s.certas ? `${plural(s.certas, 'conta fechou sozinha', 'contas fecharam sozinhas')} em 30 dias` : 'Nenhum Pix de cobrança caiu ainda'}${s.ultima_em ? `. Olhado ${quando(s.ultima_em)}` : ''}.`;
  if (!s || (!s.certas && !s.erradas)) return 'Nada passou por ela ainda.';
  const total = s.certas + s.erradas;
  const foi = s.erradas ? `${plural(s.erradas, 'falhou', 'falharam')} de ${total.toLocaleString('pt-BR')}` : `${plural(total, 'passagem', 'passagens')}, sem falha`;
  return `${foi}${s.ultima_em ? `. A última, ${quando(s.ultima_em)}` : ''}.`;
}
/** `hoje, 10:20`. */
export const quandoFoi = (fuso: string, hoje: Dia) => (t: Instante): string => `${diaFalado(partes(t, fuso).dia, hoje)}, ${horaDe(t, fuso)}`;

/** Quanto falta para a chave vencer. Avisa um mês antes, que é o tempo de trocar com calma. */
export function venceDe(expira: Instante, agora: number): { t: string; perto: boolean; foi: boolean } {
  const d = Math.ceil((Date.parse(expira) - agora) / 86_400_000);
  if (d <= 0) return { t: 'Venceu', perto: true, foi: true };
  if (d <= 60) return { t: `Vence em ${plural(d, 'dia', 'dias')}`, perto: d <= 30, foi: false };
  return { t: `Vale por mais ${plural(Math.round(d / 30), 'mês', 'meses')}`, perto: false, foi: false };
}
/** Os alcances como a tela separa: o que só olha e o que muda alguma coisa. */
export const muda = (alcance: string): boolean => /\.(marcar|gravar)$/.test(alcance);
const CURTO: Record<string, string> = {
  'agenda.ler': 'vê a agenda', 'agenda.marcar': 'marca horário', 'pacientes.ler': 'vê o cadastro', 'pacientes.gravar': 'cria cadastro', 'contatos.gravar': 'põe contato novo', 'dinheiro.ler': 'vê o recebido', 'opinioes.ler': 'vê as notas',
};
export const podeEmPalavras = (l: string[]): string => {
  const t = lista(l.map((a) => CURTO[a] ?? a));
  return t.charAt(0).toUpperCase() + t.slice(1);
};
/** Endereço para onde se manda aviso: só https, e nada de máquina da própria rede. O servidor confere de novo. */
export function enderecoRuim(t: string): string {
  if (!t.trim()) return '';
  let u: URL;
  try {
    u = new URL(t.trim());
  } catch {
    return 'Comece com https:// e cole o endereço inteiro.';
  }
  if (u.protocol !== 'https:') return 'Precisa começar com https://.';
  return u.hostname.includes('.') && !/^(\d+\.){3}\d+$|\.local$|^localhost/.test(u.hostname) ? '' : 'Este endereço não é público na internet.';
}
/** O código de um erro, tirado do recado que a pessoa leu. */
export const codigoNo = (texto: string): string | null => /Código ([0-9A-F]{4}-[0-9A-F]{4})/.exec(texto)?.[1] ?? null;
export const daParaMandar = (assunto: string, texto: string): boolean => assunto.trim().length >= 3 && Boolean(texto.trim());
/** O pedido do dinheiro de volta já abre pronto para mandar: o motivo é de quem quiser contar. */
export const DE_VOLTA = { assunto: 'Quero o dinheiro de volta', texto: 'Quero cancelar e receber de volta tudo o que paguei.', rotulo: 'O seu pedido já está pronto. Não precisa explicar o motivo', devolver: true };
/** Do que a pessoa escreve, o que parece dado de paciente. O servidor tira de novo; aqui ela vê antes de mandar. */
export function pareceDado(t: string): string {
  if (/\d{3}\.?\d{3}\.?\d{3}-?\d{2}(?!\d)/.test(t)) return 'Parece ter um CPF. Ele será tirado antes de sair daqui.';
  if (/\(?\d{2}\)?\s?9?\d{4}-?\d{4}(?!\d)/.test(t)) return 'Parece ter um telefone. Ele será tirado antes de sair daqui.';
  if (/[^\s@]+@[^\s@]+\.[a-z]{2,}/i.test(t)) return 'Parece ter um e-mail. Ele será tirado antes de sair daqui.';
  return '';
}

export type SituacaoAjuda = 'novo' | 'andando' | 'espera_clinica' | 'resolvido';
export interface Ajuda {
  id: Id; n: number; quem: string; meu: boolean; assunto: string; situacao: SituacaoAjuda; prioridade: string; codigo: string | null; tela: string | null;
  criado_em: Instante; mexeu_em: Instante; prazo_em: Instante | null; nota: number | null; versao: number; mensagens?: { quando: Instante; de: 'clinica' | 'silvea'; quem: string; texto: string }[];
}
/** Quem está com a vez, dito para quem pediu. */
export const VEZ: Record<SituacaoAjuda, string> = { novo: 'Chegou na Silvea', andando: 'A Silvea está vendo', espera_clinica: 'A Silvea respondeu', resolvido: 'Resolvido' };
