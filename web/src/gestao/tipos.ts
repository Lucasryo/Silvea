/** O contrato de docs/API-GESTAO.md em tipos, da operação à plataforma. Mudou lá, muda aqui. */
import type { Jeito } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import type { Catalogo } from '../rotinas/regra';
import type { Cargo, Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export interface Alguem { id: Id; nome: string }
export interface Colega extends Alguem { cargo: Cargo }
/** Quem não abre a ficha recebe só `oculto`. */
export type Citado = Partial<Alguem> & { oculto?: true };

export interface Decisao {
  id: string;
  tipo: 'contrato' | 'registro' | 'espera' | 'atraso' | 'passagem' | 'aviso' | 'confirmar' | 'nao_chegou' | 'fechado' | 'aberta' | 'cobrar' | 'pagar' | 'devolver' | 'receita' | 'tarefa' | 'orcamento' | 'estoque' | 'validade' | 'vencido' | 'mensagem' | 'rotina' | 'prazo' | 'cuidado' | 'guia';
  titulo: string;
  texto: string;
  hora: Instante | null;
  acao: { texto: string; tela: string; id: Id | null };
}
export interface NaClinica { compromisso_id: Id; paciente_id: Id; nome: string; profissional: string; sala: string | null; situacao: 'chegou' | 'atendimento'; inicio: Instante; ha_min: number | null; dura_min: number }
export interface Painel {
  agora: Instante;
  frase: string;
  decisoes: Decisao[];
  na_clinica: NaClinica[];
  resumo: { em_atendimento: number; esperando: number; por_vir: number; atendidos: number; faltaram: number; texto: string };
  /** De ontem para cá, só para quem configura. */
  rotinas?: { texto: string; esperam: number };
}

export interface Lote { id: Id; lote: string; vence_em: Dia | null; saldo: number; vencido: boolean }
export interface ItemEstoque {
  id: Id;
  nome: string;
  unidade: string;
  unidades: string;
  passo: number;
  entrega_dias: number;
  ativo: boolean;
  saldo: number;
  vencido: number;
  uso_por_dia: number;
  falta_dias: number | null;
  acaba_em: Dia | null;
  vence_antes: { lote_id: Id; quantidade: number; vence_em: Dia }[];
  pedir: boolean;
  lotes: Lote[];
  versao: number;
}
export type TipoMovimento = 'entrada' | 'uso' | 'perda' | 'contagem';
export interface Movimento { id: Id; tipo: TipoMovimento; lote: string; quantidade: number; destino: string | null; motivo: string | null; por: string; quando: Instante }

export interface Canal { id: Id; nome: string | null; direta: boolean; pessoas: Alguem[]; novos: number; ultimo: { de: Id; texto: string; enviado_em: Instante } | null; versao: number }
export type Resposta = 'entendi' | 'ja_vou' | 'feito' | 'em_10';
export interface Recado {
  id: Id;
  de: Alguem;
  texto: string;
  paciente: Citado | null;
  enviado_em: Instante;
  respostas: { id: Id; nome: string; resposta: Resposta; quando: Instante }[];
  tarefa: { id: Id; para: string | null; feita_em: Instante | null } | null;
}
export interface Tarefa {
  id: Id;
  texto: string;
  de: Alguem;
  para: Alguem | null;
  para_cargo: Cargo | null;
  minha: boolean;
  paciente: Citado | null;
  recado_id: Id | null;
  prazo: Instante | null;
  feita_em: Instante | null;
  feita_por: string | null;
  criada_em: Instante;
  versao: number;
}
export interface Passagem { id: Id; dia: Dia; de: Alguem; para: Alguem; texto: string; tarefas: { id: Id; texto: string; feita_em: Instante | null }[]; criada_em: Instante; lida_em: Instante | null }
export interface AvisoMural { id: Id; titulo: string; texto: string; de: Alguem; ate: Dia | null; criado_em: Instante; lido_em: Instante | null; leram: number; faltam: Alguem[] | null }
export interface Mensagem {
  id: Id;
  paciente: Citado | null;
  telefone: string | null;
  paciente_aceita: boolean | null;
  texto: string;
  situacao: 'pronta' | 'aprovada' | 'enviada' | 'cancelada';
  assunto: 'confirmacao' | 'aviso' | 'retorno';
  aprovada_por: string | null;
  criada_em: Instante;
  aviso: string;
  versao: number;
}

export type Aceita = { tipo: 'numero'; min: number; max: number; passo: number; padrao: number } | { tipo: 'opcao'; opcoes: string[]; padrao: string } | { tipo: 'texto'; maximo: number };
export interface Ajuste { chave: string; nome: string; aceita: Aceita; padrao: number | string; valor: number | string; cumpre: boolean; versao: number }
export interface Aberta { dia: number; de_min: number; ate_min: number }
export interface Horarios { dias: Aberta[]; feriados: { dia: Dia; nome: string }[]; /** A parada de quem atende no horário da clínica, e quantos têm o próprio horário. */ pausa?: { de_min: number; ate_min: number } | null; proprios?: number }

export interface DadosRegra { quando: string; limite: number | null; acao: string; exceto: string | null; profissional_id: Id | null; ligada: boolean; nota: string | null }
export interface Regra {
  id: Id;
  frase: string;
  quando: string;
  limite: number | null;
  acao: string;
  exceto: string | null;
  profissional_id: Id | null;
  ligada: boolean;
  cumpre: boolean;
  vencida_por: Id | null;
  historico: { versao: number; quem: string; quando: Instante; dados: DadosRegra }[];
  versao: number;
}
export interface PecaQuando { id: string; area: string; faixa: { inicial: number; passo: number; min: number; max: number; nome: string } | null; texto: string; cumpre: boolean }
export interface PecaAcao { id: string; texto: string; fez: string; lado: 'trava' | 'deixa' | null; areas: string[] }
export interface PecaExceto { id: string; texto: string; sim: string; areas: string[] }
export interface Regras {
  itens: Regra[];
  fixas: { id: string; frase: string; porque: string }[];
  pecas: { quando: PecaQuando[]; acoes: PecaAcao[]; exceto: PecaExceto[] };
  /** Vazio quando o módulo de rotinas está desligado. */
  rotinas?: Catalogo | null;
}

export interface PessoaDaEquipe { id: Id; nome: string; email: string; cargo: Cargo; permissoes: string[]; mais: string[]; menos: string[]; ativo: boolean; tem_pin: boolean; /** Tem agenda ligada ao próprio acesso. */ atende?: boolean; /** Segunda chave ligada. */ fator?: boolean; /** Atende e ainda não disse o registro no conselho. */ falta_registro?: boolean; versao: number }
export interface Registro { id: Id; quando: Instante; usuario: Alguem | null; acao: string; alvo: string; alvo_id: Id | null; /** Como se chama a coisa mexida, quando ela tem nome. */ alvo_nome: string | null; /** De quem se trata, mesmo quando a coisa é um horário ou uma receita. */ paciente: Alguem | null; /** De quanto para quanto, já em frase. */ mudanca?: string | null; detalhe: Record<string, unknown> | null }
export interface SessaoAberta { id: Id; pessoa: Alguem & { cargo: Cargo }; aparelho: { tipo: 'pc' | 'cel' | 'tab' | 'outro'; nome: string }; desde: Instante; visto_em: Instante; minha: boolean; sinais: { id: 'aparelho_novo' | 'hora'; texto: string }[] }
export interface Acessos { sessoes: SessaoAberta[]; recusadas: { pessoa: Alguem | null; tentativas: number; presa: boolean; ultima_em: Instante }[] }

export type Finalidade = 'mensagens' | 'campanhas' | 'imagem' | 'pesquisa' | 'gravacao';
export interface Consentimento { id: Id; finalidade: Finalidade; aceita: boolean; origem: string; usuario: string | null; quando: Instante }
/** Nulo é que ninguém perguntou, e não vale como sim. */
export interface Consentimentos { atual: Record<Finalidade, Consentimento | null>; itens: Consentimento[] }

export type SituacaoClinica = 'implantacao' | 'ativa' | 'atencao' | 'suspensa' | 'encerrada';
export interface ClinicaDaPlataforma {
  id: Id;
  nome: string;
  slug: string;
  endereco: string;
  /** A especialidade, em texto livre. O tipo de sistema é `areas`. */
  area: string | null;
  /** O tipo de sistema, a principal primeiro, e como a casa trabalha. Versão zero é quem ninguém escolheu. */
  areas: { ids: AreaId[]; jeito: Jeito; versao: number };
  situacao: SituacaoClinica;
  passo: number;
  aviso: string | null;
  plano: { id: string; nome: string };
  /** O que ficou do plano quando ele mudou com a clínica dentro: o limite maior, o recurso que saiu, o preço de antes. */
  de_antes?: { limites: Record<string, number | null>; leva: string[]; leva_ids: string[]; valor: boolean } | null;
  /** O desconto que ainda vale. */
  desconto?: { valor: number; ate: Dia | null; motivo: string } | null;
  /** Se pagou o mês, o que ficou de meses antes e os chamados que esperam a Silvea. Sem `mes`, ainda não paga. */
  em_dia?: { mes: { situacao: 'paga' | 'perdoada' | 'aberta'; em: Dia | null; vence: Dia } | null; sozinha: boolean; /** O cartão de quem assina não passou. */ recusou?: boolean; antes: { meses: number; valor: Centavos; desde: Dia } | null; chamados: number; /** O preço que sobe depois dos 30 dias de aviso. */ aumento?: { para: Centavos; em: Dia; avisados: number } | null } | null;
  responsavel: string;
  desde: Dia;
  usuarios: number;
  /** Quantas pessoas cabem hoje, já com o que foi combinado só com ela. Nulo é sem limite. */
  cabem?: number | null;
  /** Quantas pessoas ela paga além das do plano, e quanto isso soma por mês, no preço do dia da compra. */
  a_mais: number;
  a_mais_valor: Centavos;
  modulos: string[];
  usada_em: Instante | null;
  versao: number;
  /** O combinado pelo plano, sem as pessoas a mais. Nulo é o preço do plano. */
  valor: Centavos | null;
  dia_vence: number;
  telefone: string | null;
  email: string | null;
  /** Os recursos que a gerência pediu e ninguém respondeu. */
  pedidos: string[];
  experimenta: { modulo: string; ate: Dia }[];
  /** Quantas pessoas usaram em cada um dos últimos 14 dias, até hoje. */
  uso: number[];
}
export interface Plano { id: string; nome: string; preco: Centavos; usuarios_ate: number | null; /** Por mês, cada pessoa além do limite. Nulo é que este plano não vende. */ pessoa_a_mais: Centavos | null; fora: string[]; versao: number; /** Aparece no site, na abertura e em Meu plano, nesta ordem. */ no_site: boolean; ordem: number; destaque: boolean; /** O que o site diz dele. Nulo, o site escreve pelo tamanho. */ para: string | null; resolve: string | null }
export interface RegistroPlataforma { id: Id; quando: Instante; acao: string; quem: string | null; clinica: { id: Id; nome: string } | null; detalhe: Record<string, unknown> | null }
