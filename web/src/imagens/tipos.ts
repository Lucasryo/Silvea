import type { Dia, Id, Instante } from '../nucleo/tipos';

export type Ponto = [number, number];
export interface Regiao { x0: number; y0: number; x1: number; y1: number; ux: number; uy: number; dx: number; dy: number }
/** O que o servidor leu do arquivo do aparelho. O visor desenha com isto e com os bytes do quadro. */
export interface Dados {
  linhas?: number;
  colunas?: number;
  amostras?: number;
  bits?: number;
  guardados?: number;
  alto?: number;
  sinal?: boolean;
  foto?: string;
  planar?: boolean;
  sintaxe?: string;
  quadros?: number;
  /** Onde começa o primeiro quadro no arquivo e quantos bytes tem cada um. */
  pixels?: [number, number];
  /** Apertado: os pedaços de cada quadro, com o começo e o tamanho. */
  partes?: [number, number][][];
  regioes?: Regiao[];
  /** Milímetros por ponto: na altura e na largura. */
  espaco?: [number, number];
  no_detector?: boolean;
  aspecto?: [number, number];
  lado?: 'L' | 'R';
  janelas?: [number, number][];
  vezes?: number;
  mais?: number;
  avesso?: boolean;
  ms?: number;
  paleta?: { conta: number; primeiro: number; bits: number; onde: [number, number][] };
  mini?: { w: number; h: number; b: string };
  pdf?: [number, number];
}
export type Formato = 'dicom' | 'pdf' | 'jpg' | 'png';
export interface Imagem { id: Id; numero: number | null; formato: Formato; quadros: number; tamanho: number; nome: string | null; dados: Dados }
export interface Serie { id: Id; numero: number | null; modalidade: string | null; descricao: string | null; imagens: Imagem[] }
export type TipoMarca = 'distancia' | 'angulo' | 'elipse' | 'nota';
export type Unidade = 'mm' | 'mm2' | 'graus';
export interface Marca {
  id: Id;
  instancia_id: Id;
  quadro: number;
  tipo: TipoMarca;
  pontos: Ponto[];
  nome: string | null;
  valor: number | null;
  unidade: Unidade | null;
  media: number | null;
  desvio: number | null;
  quando: Instante;
  por: string;
  minha: boolean;
  versao: number;
}
export interface Dito { nome: string | null; codigo: string | null; nascimento: Dia | null; sexo: string | null; acesso: string | null }
export interface Curto {
  id: Id;
  modalidade: string | null;
  descricao: string | null;
  feito_em: Instante;
  chegou_em: Instante;
  ultima_em: Instante;
  casou: 'sozinho' | 'pessoa' | null;
  pedido_id: Id | null;
  aparelho: string | null;
  imagens: number;
  quadros: number;
  marcas: number;
  capa: { id: Id; formato: Formato; quadros: number; dados: Dados } | null;
  versao: number;
}
export interface Estudo {
  id: Id;
  modalidade: string | null;
  descricao: string | null;
  feito_em: Instante;
  chegou_em: Instante;
  aparelho: string | null;
  casou: Curto['casou'];
  dito: Dito;
  duvida: string | null;
  tirado: boolean;
  pedido: { id: Id; descricao: string; indicacao: string | null } | null;
  paciente: { id: Id; nome: string; nascimento: Dia | null } | null;
  series: Serie[];
  marcas: Marca[];
  versao: number;
}
export interface Pedido {
  id: Id;
  modalidade: string;
  descricao: string;
  indicacao: string | null;
  comeca_em: Instante;
  acesso: string;
  pedido_em: Instante;
  por: string;
  cancelado: boolean;
  versao: number;
}
export interface DoPaciente { estudos: Curto[]; pedidos: Pedido[] }
export interface Sugestao { paciente: { id: Id; nome: string; nascimento: Dia | null }; pedido_id: Id | null; porque: string[]; certeza: 'alta' | 'media' | 'baixa' }
export interface SemDono extends Curto { dito: Dito; duvida: string | null; sugestoes: Sugestao[] }
export interface NoTempo { nome: string; unidade: Unidade; pontos: { marca_id: Id; estudo_id: Id; instancia_id: Id; quadro: number; feito_em: Instante; valor: number }[] }

export interface Teste { pedido_em: Instante; certo: boolean | null; texto: string | null }
export interface Aparelho {
  id: Id;
  ae: string;
  ip: string | null;
  nome: string;
  modalidade: string | null;
  sala_id: Id | null;
  situacao: 'esperando' | 'aceito' | 'recusado';
  visto_em: Instante | null;
  visto_ip: string | null;
  recebidos: number;
  erro: string | null;
  versao: number;
  teste: Teste | null;
}
export interface Pacs { id: Id; nome: string; ae: string; endereco: string; porta: number; certo: boolean | null; erro: string | null; visto_em: Instante | null; versao: number; teste: Teste | null }
export interface Pasta { id: Id; caminho: string; modalidade: string | null; versao: number }
export interface Ponte { id: Id; maquina: string; programa: string; pareada_em: Instante; vista_em: Instante | null; fila: number; mais_velha_em: Instante | null; escuta: { ae?: string; porta?: number; ip?: string }; por: string }
export interface Tela {
  agora: Instante;
  ajustes: { ae: string; porta: number; guarda_dias: number; versao: number };
  pontes: Ponte[];
  aparelhos: Aparelho[];
  pacs: Pacs[];
  pastas: Pasta[];
  sem_dono: number;
}
