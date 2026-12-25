import type { Id, Instante } from '../nucleo/tipos';

/** O que os dois lados sabem da sala. `comecou_em` é a hora em que se viram. */
export interface Sala {
  id: Id;
  paciente_aqui: boolean;
  equipe_aqui: boolean;
  aceito_em: Instante | null;
  lugar: string | null;
  comecou_em: Instante | null;
  encerrado_em: Instante | null;
  encerrado_como: 'equipe' | 'atendimento' | 'tempo' | null;
  fotos: number;
  versao: number;
}
/** O passe vale para esta janela, até outra entrar no lugar dela. */
export interface Entrada { sala: Sala; passe: string; depois: number; caminhos: RTCIceServer[] }
export interface Escuta { sala?: Sala; sinais?: Sinal[]; depois?: number; fora?: boolean }

export type Lado = 'equipe' | 'paciente';
/** Recado pelo servidor, antes de os aparelhos se acharem. `eu` muda a cada vez que a tela abre. */
export type Sinal = { eu: string; para?: string | undefined } & (
  | { t: 'oi' }
  | { t: 'refaz'; nova?: boolean }
  | { t: 'oferta'; n: number; nova: boolean; sdp: string }
  | { t: 'resposta'; n: number; sdp: string }
  | { t: 'gelo'; n: number; c: RTCIceCandidateInit }
);
/** Recado direto entre os aparelhos. Não passa pelo servidor. */
export type Dito =
  | { t: 'estado'; camera: boolean; rede: boolean; som: boolean; mostra: string | null }
  | { t: 'ponteiro'; x: number; y: number; vivo: boolean }
  | { t: 'aponta'; pede: boolean }
  | { t: 'marca'; regiao: string; lado: string | null; forca: number; ponto: [number, number, number] }
  | { t: 'foto'; id: Id }
  | { t: 'foto_nao'; id: Id; porque: 'nao_quis' | 'sem_camera' }
  | { t: 'outra_camera' };

/** O que a consulta sabe do vídeo antes de abrir. */
export interface VideoDaConsulta {
  cabe: boolean;
  minha?: boolean;
  por_video?: boolean;
  janela?: Janela;
  abre_em?: Instante | null;
  area?: string;
  ato?: string;
  falta_presencial?: boolean;
  telefone?: string | null;
  /** Do animal: é o tutor quem aparece no vídeo. */
  tutor?: string | null;
  rele?: boolean;
  sala?: Sala | null;
  conversas: (Sala & { termo: string | null; termo_resumo: string | null; excecao: string | null })[];
}
export type Janela = 'cedo' | 'aberta' | 'passou' | 'fechada';
/** O que o celular do paciente sabe antes de entrar. */
export interface VideoDoLink {
  ligado: boolean;
  janela: Janela;
  abre_em: Instante | null;
  profissional: string;
  conselho: string | null;
  area: string;
  ato: string;
  rele: boolean;
  sala: Sala | null;
  termo: { resumo: string; pontos: { titulo: string; texto: string }[] };
}
