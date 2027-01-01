import type { Plano, RegistroPlataforma } from '../gestao/tipos';
import { busca, ErroApi } from '../nucleo/api';
import { guardaNoAparelho } from '../nucleo/envio';
import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';
import type { Dia, Id, Instante } from '../nucleo/tipos';
import { conta, FUSO, quemFez } from './dados';
import type { Fato, Trecho } from './sistema';

export * from './papel';

export type Periodo = '1h' | '24h' | '7d' | '30d';
export const PERIODOS: { v: Periodo; t: string }[] = [{ v: '1h', t: '1 hora' }, { v: '24h', t: '24 horas' }, { v: '7d', t: '7 dias' }, { v: '30d', t: '30 dias' }];
export interface Medidas { agora: Instante; passo_s: number; pedacos: number; linha: Trecho[]; antes: { pedidos: number; falhas: number; recusas: number }; fatos: Fato[] }

export interface Folga { alvo: number; bom: number; gasto_min: number; cabe_min: number }
export interface DiaDeSaude { dia: Dia; bom: number; perdidos: number; pedidos: number; falhas: number; recusas: number; p95_ms: number; banco_mb: number; fora: number }
export interface Soma { pedidos: number; falhas: number; recusas: number; p95_ms: number; telas: number; pessoas: number; clinicas: number }
export interface Resumo {
  agora: Instante; telas: number; erros: { abertos: number; novos: number; voltaram: number };
  incidentes: { id: Id; nivel: 'mal' | 'olhar'; titulo: string; texto: string; abriu_em: Instante; assumido: boolean; erro?: Pick<Erro, 'titulo' | 'onde' | 'origem'> | null }[];
  /** Por situação. `a_pagar` é quem abriu e ainda não fez o primeiro pagamento. */ clientes: Record<string, number>; paradas: number; pedidos: number; /** Quem pediu para abrir a clínica e espera resposta. */ querem_entrar?: number; chamados?: { novos_sem_dono: number; passaram_do_prazo: number }; /** O que vence primeiro, para abrir direto na conversa. */ chamado_da_vez?: Id | null; atrasadas: number; versao: { nome: string; desde: Instante } | null;
  hoje: Soma; antes: Soma; piores: { id: Id; titulo: string; onde: string; origem: string; vezes: number; ultima: Instante; clinicas: number }[];
  fatos: (Fato & { id: Id; clinica: { id: Id; nome: string } | null })[]; dias: DiaDeSaude[]; meta: Folga;
}

/** 99,98%: duas casas, sem arredondar para cem o que não foi cem. */
export const porCento = (b: number, casas = 2): string => `${(Math.floor(b * 100 * 10 ** casas + 1e-6) / 10 ** casas).toLocaleString('pt-BR', { maximumFractionDigits: casas })}%`;
/** Quanto mudou de um período para o outro. Sem base para comparar, não inventa. */
export function mudou(de: number, para: number): { t: string; d: number } | null {
  if (!de) return null;
  const d = Math.round(((para - de) / de) * 100);
  // Dez vezes mais é começo de conta, não crescimento.
  if (d > 900) return null;
  return { d, t: d === 0 ? 'igual à semana passada' : `${Math.abs(d)}% ${d > 0 ? 'a mais' : 'a menos'} que na semana passada` };
}
export const milhar = (n: number): string => (n >= 1_000_000 ? `${(n / 1e6).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} mi` : n >= 10_000 ? `${(n / 1e3).toLocaleString('pt-BR', { maximumFractionDigits: n >= 100_000 ? 0 : 1 })} mil` : n.toLocaleString('pt-BR'));
export function ha(quando: Instante, agora = Date.now()): string {
  const s = Math.max(0, Math.round((agora - Date.parse(quando)) / 1000));
  if (s < 60) return 'agora';
  const m = Math.floor(s / 60);
  if (m < 60) return `há ${m} min`;
  const h = Math.floor(m / 60);
  if (h < 24) return `há ${h} h`;
  return `há ${plural(Math.floor(h / 24), 'dia', 'dias')}`;
}
/** Hoje, 14:32. */
export const quando = (t: Instante, agora = Date.now()): string => `${alta(diaFalado(partes(t, FUSO).dia, partes(agora, FUSO).dia))}, ${horaDe(t, FUSO)}`;
const doisZeros = (n: number): string => String(n).padStart(2, '0');
export function comSegundo(t: Instante): string {
  const d = new Date(t);
  return `${horaDe(t, FUSO)}:${doisZeros(d.getUTCSeconds())}`;
}
/** O código que a pessoa lê para nós: os oito primeiros do número do pedido. */
export const codigoDe = (id: string): string => id.replaceAll('-', '').slice(0, 8).replace(/^(.{4})/, '$1-').toUpperCase();

export type NivelRegistro = 'erro' | 'lotado' | 'recusado' | 'lento' | 'aviso' | 'normal';
export const NIVEIS: { v: NivelRegistro; t: string; um: string }[] = [
  { v: 'erro', t: 'Falhas', um: 'Falhou' }, { v: 'lotado', t: 'Lotação', um: 'Lotado' }, { v: 'recusado', t: 'Recusados', um: 'Recusado' },
  { v: 'lento', t: 'Lentos', um: 'Demorou' }, { v: 'aviso', t: 'Avisos', um: 'Aviso' }, { v: 'normal', t: 'Normais', um: 'Normal' },
];
export interface Registro { id: Id; em: Instante; nivel: NivelRegistro; servidor: string; versao: string; metodo: string; rota: string; status: number; ms: number; codigo: string | null; texto: string | null; aparelho: string | null; origem: string | null; erro_id: Id | null; clinica: { id: Id; nome: string } | null }
export type Opcao = { v: string; t: string; n: number };
export const FACETAS = ['rota', 'clinica', 'codigo', 'servidor', 'versao', 'aparelho'] as const;
export type Faceta = (typeof FACETAS)[number];
export interface Registros { itens: Registro[]; cursor: string | null; topo: string | null; pilhas?: { i: number; n: number; nivel: NivelRegistro }[]; de?: Instante; ate?: Instante; pedacos?: number; opcoes?: Record<Faceta, Opcao[]> }

export type OrigemErro = 'servidor' | 'tela' | 'tarefa';
export const ORIGENS: Record<OrigemErro, string> = { servidor: 'Servidor', tela: 'Tela', tarefa: 'Tarefa' };
export type EstadoErro = 'aberto' | 'resolvido' | 'ignorado';
export interface Erro { id: Id; origem: OrigemErro; titulo: string; onde: string; primeira: Instante; ultima: Instante; vezes: number; versao_primeira: string; versao_ultima: string; estado: EstadoErro; resolvido_em: Instante | null; resolvido_na: string | null; voltou_em: Instante | null; versao: number; dono: { id: Id; nome: string } | null; novo: boolean; clinicas: number; horas: number[]; /** Consulta demorada, que não é falha. */ lento?: boolean }
export interface ErroInteiro extends Erro {
  pilha: string | null; rodando: string; linha: { hora: Instante; vezes: number }[]; onde_foi: { id: Id; nome: string; vezes: number; ultima: Instante }[];
  aparelhos: { aparelho: string; vezes: number }[]; vezes_recentes: { id: Id; em: Instante; servidor: string; versao: string; metodo: string; rota: string; status: number; ms: number; aparelho: string | null; clinica: string | null }[];
  passos: { id: Id; quando: Instante; acao: string; quem: string | null; detalhe: Record<string, unknown> }[];
}

export type SituacaoNota = 'investigando' | 'identificado' | 'acompanhando' | 'resolvido';
export const SITUACOES: Record<SituacaoNota, string> = { investigando: 'Investigando', identificado: 'Causa encontrada', acompanhando: 'Corrigido, de olho', resolvido: 'Resolvido' };
export interface Incidente { id: Id; regra: string; nivel: 'mal' | 'olhar'; titulo: string; titulo_publico: string | null; texto: string; recurso: string | null; erro_id: Id | null; /** O defeito que abriu o alerta, para a tela dizer em português o que é. */ erro?: { titulo: string; onde: string; origem: string } | null; abriu_em: Instante; visto_em: Instante; fechou_em: Instante | null; assumido_em: Instante | null; assumido_por: string | null; /** Alguém disse que soube: o aviso para de insistir. */ viu_em?: Instante | null; viu_por?: string | null; publico: boolean; versao: number; notas: { id: Id; quando: Instante; quem: string | null; situacao: SituacaoNota; texto: string; publico: boolean }[] }
export interface Regra { id: string; nome: string; conta: string; nivel: 'mal' | 'olhar'; padrao: number | null; unidade: string | null; limite: number | null; ligada: boolean; silencio_ate: Instante | null; versao: number }
/** 1 pedido, 3 minutos, 5%. */
export const limiteDe = (n: number, u: string | null): string => (u === '%' ? `${n}%` : `${n} ${n === 1 && u ? u.replace(/^vezes$/, 'vez').replace(/s$/, (x) => (u === 'ms' ? x : '')) : u}`);
export interface Incidentes { itens: Incidente[]; contas: { graves: number; trinta: number; minutos: number | null }; regras: Regra[] }
export interface Canal { id: Id; nome: string; tipo: 'slack' | 'discord' | 'outro'; dica: string; nivel: 'mal' | 'olhar'; ativo: boolean; ultimo_em: Instante | null; ultimo_erro: string | null; versao: number }
export const duracaoDe = (i: Pick<Incidente, 'abriu_em' | 'fechou_em'>, agora = Date.now()): string => {
  const m = Math.max(1, Math.round(((i.fechou_em ? Date.parse(i.fechou_em) : agora) - Date.parse(i.abriu_em)) / 60_000));
  return m < 60 ? `${m} min` : m < 1440 ? `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60}` : ''}` : plural(Math.floor(m / 1440), 'dia', 'dias');
};

export interface Rota { rota: string; pedidos: number; falhas: number; recusados: number; media_ms: number; p50_ms: number; p95_ms: number; p99_ms: number; antes: Omit<Rota, 'antes'> | null }

/** O endereço de uma tela com filtro: `#registros/clinica=...&nivel=erro`. Dá para mandar a alguém. */
export const lugar = (tela: string, f: Record<string, string | null | undefined> = {}): string => {
  const q = busca(f).slice(1);
  return `#${tela}${q ? `/${q}` : ''}`;
};
export const filtroDe = (t: string | null): Record<string, string> => (t && t.includes('=') ? Object.fromEntries(new URLSearchParams(t)) : {});

/** O nome da clínica no fim da frase, sem o ponto que a pessoa escreveu na anotação. */
export const comCasa = (t: string, casa: string | null | undefined): string => (casa ? `${t.replace(/[.\s]+$/, '')}, em ${casa}` : t);
/** O que a equipe fez, numa frase só, com quem fez. */
export const fala = (f: Pick<Fato, 'acao' | 'quem' | 'quando' | 'detalhe'> & { clinica: string | { nome: string } | null }, planos: Plano[]): string => {
  const casa = typeof f.clinica === 'string' ? f.clinica : f.clinica?.nome;
  if (f.acao === 'subiu_versao') return `Versão ${String(f.detalhe.versao).slice(0, 12)} entrou no ar`;
  const r: RegistroPlataforma = { id: '', quando: f.quando, acao: f.acao, quem: f.quem, clinica: casa ? { id: '', nome: casa } : null, detalhe: f.detalhe };
  return `${quemFez(f)} ${comCasa(conta(r, planos), casa)}`;
};

/** Baixa a planilha que o servidor montou. Quem levou o quê fica na auditoria. */
export async function exporta(o_que: 'auditoria' | 'registros' | 'uso', filtro: Record<string, string>): Promise<void> {
  const r = await fetch('/api/v1/plataforma/exportar', { method: 'POST', credentials: 'same-origin', headers: { 'content-type': 'application/json', 'x-silvea': '1' }, body: JSON.stringify({ o_que, filtro }) });
  if (!r.ok) {
    const j = (await r.json().catch(() => null)) as { erro?: { codigo: string; mensagem: string } } | null;
    throw new ErroApi(r.status, j?.erro?.codigo ?? 'interno', j?.erro?.mensagem ?? 'A planilha não saiu. Tente de novo.');
  }
  guardaNoAparelho(await r.blob(), `silvea-${o_que}-${partes(Date.now(), FUSO).dia}.csv`);
}
