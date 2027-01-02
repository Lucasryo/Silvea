import { alta, MESES } from '../nucleo/tempo';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';
import type { IdLimite } from '../ligacoes/limites';

/** O que o painel sabe da empresa Silvea: dinheiro, chegada, chamados, saúde, limites, ligações e máquinas. Segue docs/API-LIGACOES.md. */
export interface Casa { id: Id; nome: string }
export interface MesDeReceita { mes: Dia; comeco: Centavos; nova: Centavos; voltou: Centavos; cresceu: Centavos; encolheu: Centavos; perdida: Centavos; fim: Centavos; recebido: Centavos; gasto: Centavos; clinicas: number }
export type TipoMovimento = 'nova' | 'voltou' | 'cresceu' | 'encolheu' | 'perdida';
export type FaixaAtraso = '1a7' | '8a30' | '31a60' | 'mais';
export interface Financeiro {
  hoje: { recorrente: Centavos; clinicas: number; media: Centavos; a_receber: Centavos; atrasado: Centavos };
  meses: MesDeReceita[];
  /** Em centésimos de por cento, como todo o dinheiro do sistema: 9310 é 93,1%. Nulo antes de completar um ano de conta. */
  retencao: { liquida: number | null; bruta: number | null; clinicas: number | null };
  planos: { plano: string; clinicas: number; valor: Centavos }[];
  atraso: { faixa: FaixaAtraso; clinicas: number; valor: Centavos }[];
  previsao: { mes: Dia; certo: Centavos; provavel: Centavos; conta: string }[];
  turmas: { mes: Dia; entraram: number; ficaram: number[] }[];
}
export interface Movimento { id?: string; o_que?: string; deduzido?: boolean; quando: Instante; clinica: Casa; tipo: TipoMovimento; de: Centavos | null; para: Centavos | null; motivo: string | null }
export type TipoGasto = 'servidor' | 'ferramenta' | 'gente' | 'imposto' | 'venda' | 'outro';
export interface Gasto { id: Id; nome: string; valor: Centavos; mes: Dia; todo_mes: boolean; ate?: Dia | null; tipo: TipoGasto; versao: number }
export const GASTOS: Record<TipoGasto, string> = { gente: 'Gente', servidor: 'Servidores', ferramenta: 'Ferramentas', imposto: 'Impostos', venda: 'Vendas', outro: 'Outros' };
export const MOVIMENTOS: Record<TipoMovimento, { t: string; soma: 1 | -1; diz: string }> = {
  nova: { t: 'Entraram', soma: 1, diz: 'Clínicas que começaram a pagar neste mês.' },
  voltou: { t: 'Voltaram', soma: 1, diz: 'Tinham parado de pagar e voltaram.' },
  cresceu: { t: 'Cresceram', soma: 1, diz: 'Já pagavam, e passaram a pagar mais.' },
  encolheu: { t: 'Encolheram', soma: -1, diz: 'Continuam, e passaram a pagar menos.' },
  perdida: { t: 'Saíram', soma: -1, diz: 'Deixaram de pagar neste mês.' },
};
export const TIPOS = Object.keys(MOVIMENTOS) as TipoMovimento[];
export const nomeMes = (d: Dia): string => MESES[Number(d.slice(5, 7)) - 1]!;
export const mesCurto = (d: Dia): string => nomeMes(d).slice(0, 3);
export const mesAno = (d: Dia): string => `${alta(nomeMes(d))} de ${d.slice(0, 4)}`;

/** Um degrau da escada do mês: de que altura saiu e em que altura parou. */
export interface Degrau { tipo: TipoMovimento; valor: Centavos; de: Centavos; ate: Centavos }
/** Do começo ao fim do mês, só com o que aconteceu. A ordem é fixa: primeiro o que entrou, depois o que se perdeu. */
export function escada(m: MesDeReceita): Degrau[] {
  let y = m.comeco;
  return TIPOS.filter((t) => m[t] !== 0).map((tipo) => {
    const valor = Math.abs(m[tipo]);
    const de = y;
    y += valor * MOVIMENTOS[tipo].soma;
    return { tipo, valor, de, ate: y };
  });
}
/** Onde a escada começa e termina na altura, com folga em cima e embaixo. Não parte do zero: quem fala é a posição, não o tamanho do começo. */
export function alcance(m: MesDeReceita): [number, number] {
  const v = [m.comeco, m.fim, ...escada(m).map((d) => d.ate)];
  const [a, b] = [Math.min(...v), Math.max(...v)];
  const folga = Math.max((b - a) * 0.18, b * 0.02, 1);
  return [Math.max(0, a - folga), b + folga];
}
/** De cada R$ 100 que pagavam há um ano, quantos continuam. */
export const deCem = (centesimos: number): number => Math.round(centesimos / 100);

export interface Implantacao {
  etapas: { id: string; nome: string }[];
  itens: { clinica: Casa; etapa: string; desde: Instante; dias: number; quem: { id: Id; nome: string } | null; feito: Record<Marco, boolean>; trava: string | null; versao: number; telefone: string | null; responsavel: string; /** O que a própria clínica conta: as três respostas, o passo de agora e há quantos dias ninguém mexe. */ dentro: { com: 'sozinho' | 'secretaria' | 'equipe' | null; recebe: 'particular' | 'convenio' | 'os_dois' | null; vem: 'agora' | 'sistema' | null; onde: string; falta: string; aberta: boolean; parada_dias: number | null } | null }[];
}
export type Marco = 'area' | 'equipe' | 'pacientes' | 'agenda' | 'primeiro_atendimento' | 'primeiro_recebimento';
export const MARCOS: Record<Marco, string> = { area: 'Área', equipe: 'Equipe', pacientes: 'Pacientes', agenda: 'Agenda', primeiro_atendimento: 'Atendeu', primeiro_recebimento: 'Recebeu' };
export const ORDEM_MARCOS = Object.keys(MARCOS) as Marco[];
/** O primeiro que falta: é ali que a clínica está parada. Quem só atende por convênio recebe da operadora semanas depois, e não está parado. */
export const paradaEm = (f: Record<Marco, boolean>, recebe?: string | null): Marco | null => ORDEM_MARCOS.find((m) => !f[m] && !(m === 'primeiro_recebimento' && recebe === 'convenio')) ?? null;

export type SituacaoChamado = 'novo' | 'andando' | 'espera_clinica' | 'resolvido';
export type Prioridade = 'normal' | 'alta' | 'parou';
export interface Fala { quando: Instante; de: 'clinica' | 'silvea' | 'nota'; quem: string; texto: string }
export interface Chamado {
  id: Id; n: number; clinica: Casa; quem: string; assunto: string; situacao: SituacaoChamado; prioridade: Prioridade; dono: { id: Id; nome: string } | null;
  tela: string | null; codigo: string | null; registro: Id | null; erro_id: Id | null; criado_em: Instante; primeira_resposta_min: number | null; prazo_em: Instante | null; nota: number | null; versao: number; mexeu_em?: Instante; mensagens?: Fala[];
}
export const SITUACOES_CHAMADO: Record<SituacaoChamado, string> = { novo: 'Novo', andando: 'Com a gente', espera_clinica: 'Com a clínica', resolvido: 'Resolvido' };
export const PRIORIDADES: Record<Prioridade, string> = { normal: 'Normal', alta: 'Alta', parou: 'Parou o trabalho' };
const PESO: Record<Prioridade, number> = { parou: 0, alta: 1, normal: 2 };
const VEZ: Record<SituacaoChamado, number> = { novo: 0, andando: 0, espera_clinica: 1, resolvido: 2 };
/** Primeiro o que espera por nós, do mais grave ao menos, e dentro disso o prazo que vence antes. */
export const filaDe = (v: Chamado[]): Chamado[] => [...v].sort((a, b) => VEZ[a.situacao] - VEZ[b.situacao] || (a.situacao === 'resolvido' ? Date.parse(b.criado_em) - Date.parse(a.criado_em) : PESO[a.prioridade] - PESO[b.prioridade] || Date.parse(a.prazo_em ?? a.criado_em) - Date.parse(b.prazo_em ?? b.criado_em)));
/** Quanto falta para responder. Só vale enquanto a vez é nossa. */
export function prazo(c: Pick<Chamado, 'situacao' | 'prazo_em'>, agora = Date.now()): { t: string; mal: boolean } | null {
  if (!c.prazo_em || c.situacao === 'resolvido' || c.situacao === 'espera_clinica') return null;
  const m = Math.round((Date.parse(c.prazo_em) - agora) / 60_000);
  const n = Math.abs(m);
  const t = n < 60 ? `${n} min` : n < 2880 ? `${Math.round(n / 60)} h` : `${Math.round(n / 1440)} dias`;
  return m < 0 ? { t: `passou há ${t}`, mal: true } : { t: `responder em ${t}`, mal: false };
}

export interface SaudeDaCasa { clinica: Casa; pontos: number; antes: number | null; partes: { nome: string; pontos: number; de: number; porque: string }[] }
/** A parte que mais tira pontos, que é por onde a conversa começa. */
export const piorParte = (s: SaudeDaCasa): SaudeDaCasa['partes'][number] | null => s.partes.reduce<SaudeDaCasa['partes'][number] | null>((a, p) => (p.pontos < p.de && (!a || p.de - p.pontos > a.de - a.pontos) ? p : a), null);
export const tomDaSaude = (n: number): '' | 'atencao' | 'critico' => (n < 40 ? 'critico' : n < 65 ? 'atencao' : '');

export interface Tarefa { id: Id; texto: string; clinica: Casa | null; para: { id: Id; nome: string } | null; ate: Dia | null; feita_em: Instante | null; versao: number }
export type Quando = 'atrasada' | 'hoje' | 'depois' | 'sem';
export const QUANDO: Record<Quando, string> = { atrasada: 'Passou do dia', hoje: 'Hoje', depois: 'Depois', sem: 'Sem dia' };
export const quandoDe = (t: Pick<Tarefa, 'ate'>, hoje: Dia): Quando => (!t.ate ? 'sem' : t.ate < hoje ? 'atrasada' : t.ate === hoje ? 'hoje' : 'depois');

export type Limites = Partial<Record<IdLimite, number | null>>;
export interface LimiteDaCasa { id: IdLimite; nome: string; usado: number; teto: number | null; do_plano: number | null; excecao: { teto: number | null; ate: Dia | null; motivo: string } | null }
export interface Perto { clinica: Casa; plano?: string; id: IdLimite; nome: string; usado: number; teto: number }

export interface LigacaoNossa { id: string; nome: string; clinicas: number; certas: number; erradas: number; parada: { motivo: string; desde: Instante; quem?: string | null } | null; com_problema: { clinica: Casa; erro: string | null; desde?: Instante | null }[] }
export interface Provedor { id: string; ligado: boolean; final: string | null; remetente: string | null; servidor: string | null; porta: number | null; usuario: string | null; mudou_em: Instante | null; versao: number; /** A última que tentou sair, o que o serviço respondeu quando não saiu, e quantas esperam. */ usado_em: Instante | null; ultimo_erro: string | null; esperando: number }
/** A conta que recebe a mensalidade. `teste` é a chave de mentira do fornecedor; `endereco`, só no computador de quem desenvolve. */
export interface ProvedorDaCobranca { id: string; ligado: boolean; final: string | null; teste: boolean; avisos_em: string; endereco: string | null; mudou_em: Instante | null; versao: number; usado_em: Instante | null; ultimo_erro: string | null }
/** A credencial num prestador de certificado em nuvem. `endereco_pronto` é o que ele publica; `pede`, com quem se consegue. */
export interface ProvedorDaNuvem { id: string; nome: string; empresa: string; pede: string; endereco_pronto: string | null; endereco_de_ensaio: string | null; ligado: boolean; final: string | null; cliente: string | null; endereco: string | null; mudou_em: Instante | null; versao: number; usado_em: Instante | null; ultimo_erro: string | null }

export interface Dev {
  versao: string; migracoes: { n: number; nome: string; em: Instante }[]; filas: { nome: string; esperando: number; mais_velha_s: number; falhas: number }[]; banco: { conexoes: number; cabem: number; mais_longa_s: number; travas: number; consultas: number };
  api: { chamadas_24h: number; erradas: number; chaves_ativas: number; por_rota: { rota: string; chamadas: number; erradas: number; ms: number }[] }; avisos: { certos: number; errados: number; esperando: number };
}
export interface Entrega { id: Id; quando: Instante; clinica: Casa; evento: string; destino?: string | null; situacao: 'certa' | 'errada' | 'espera'; status: number | null; ms: number | null; tentativa: number; erro: string | null; proxima_em: Instante | null }

export interface Peca { id: string; nome: string; papel: string; no_ar: boolean; desde: Instante | null; texto: string }
export interface Estrutura {
  pecas: Peca[]; replica: { ligada: boolean; atraso_s: number | null; atraso_bytes: number | null } | null; copia: { ultima: Instante | null; ultima_certa: boolean | null; prova: Instante | null; prova_certa: boolean | null };
  /** Em MB. */
  espaco: { usado: number; total: number | null; banco: number; cheio_em_dias: number | null }; folga: { pedidos_s: number; medida: boolean; pico: number; cabem_clinicas: number | null; conta: string };
  ia: { ligada: boolean; onde: string | null; certas: number; erradas: number; ms: number | null }; ouvido: { ligado: boolean; onde: string | null }; falta: { o_que: string; porque: string }[];
}
/**
 * O desenho inteiro: o que o servidor mede, mais as quatro peças que ele conta à parte. A porta de entrada só existe quando há mais
 * de um servidor para dividir, e se esta tela abriu, ela está de pé.
 */
export function pecasDe(v: Estrutura): Peca[] {
  const servidores = v.pecas.filter((p) => p.id.startsWith('servidor'));
  const { ultima, ultima_certa } = v.copia;
  return [
    ...(servidores.length > 1 ? [{ id: 'entrada', nome: 'Distribuidor', papel: 'Recebe todo mundo e divide entre os servidores', no_ar: true, desde: null, texto: `Divide entre ${servidores.length}.` }] : []),
    ...v.pecas,
    ...(v.replica ? [] : [{ id: 'reserva', nome: 'Banco de reserva', papel: 'Repete o principal ao vivo', no_ar: false, desde: null, texto: 'Assume se o principal cair.' }]),
    { id: 'copia', nome: 'Cópia', papel: 'Guarda tudo fora da máquina', no_ar: !!ultima && ultima_certa !== false, desde: null, texto: !ultima ? 'Nenhuma saiu ainda.' : ultima_certa === false ? 'A última falhou.' : 'Saindo sozinha.' },
    { id: 'ia', nome: 'IA', papel: 'Escreve e responde dentro da tela', no_ar: v.ia.ligada, desde: null, texto: v.ia.ligada ? `${v.ia.certas} respostas em 24 horas.` : 'As telas trabalham sem ela.' },
    { id: 'ouvido', nome: 'Transcrição', papel: 'Transforma a consulta em texto', no_ar: v.ouvido.ligado, desde: null, texto: v.ouvido.ligado ? 'Pronta para ouvir.' : 'O ditado do navegador continua.' },
  ];
}
/** Peça que nunca foi ligada não é queda: o trabalho segue sem ela, e a lista do que falta diz o porquê. */
export const semLigar = (v: Estrutura, id: string): boolean => (id === 'ia' ? !v.ia.ligada : id === 'ouvido' ? !v.ouvido.ligado : id === 'reserva' ? !v.replica : id === 'copia' ? !v.copia.ultima : false);
/** `41 s`, `6 min`, `3 h`: há quanto tempo a coisa mais velha da fila espera. */
export const espera = (s: number): string => (s < 60 ? `${Math.round(s)} s` : s < 3600 ? `${Math.round(s / 60)} min` : s < 172_800 ? `${Math.round(s / 3600)} h` : `${Math.round(s / 86_400)} dias`);
