import { cpf, telefone } from '../pacientes/diz';
import { diaCheio } from '../nucleo/tempo';
import type { Id, Instante } from '../nucleo/tipos';
import type { Chave } from './tipos';

export type Modo = 'le' | 'pede' | 'faz';
export interface Alcance { id: string; texto: string }
export interface Ia extends Chave { modo: Modo; /** A casa de quem entrou por consentimento. */ de: string | null; entre_de_novo: boolean; esperando: number }
export interface Ias { endereco: string; itens: Ia[]; alcances: Alcance[]; modos: { id: Modo; nome: string; texto: string }[] }
export interface PedidoIa {
  id: Id; numero: number; versao: number; ia: { id: Id; nome: string }; ferramenta: string; titulo: string; por_que: string | null;
  situacao: 'espera' | 'aprovado' | 'recusado' | 'vencido' | 'desfeito'; criado_em: Instante; vence_em: Instante; ajustado: boolean; decidido_em: Instante | null; decidido_por: string | null; recado: string | null;
  quem: string | null; paciente_id: Id | null; tipo: string | null; tipo_id: Id | null; profissional: string | null; profissional_id: Id | null; quando: Instante | null;
  mudancas: { campo: string; antes: unknown; depois: unknown }[]; visto: number | null; pode: boolean; tem_volta: boolean; alvo: Id | null; feito: Id | null;
}

const VERBO: Record<string, [string, string]> = {
  marcar_horario: ['Marcar', ''], confirmar_horario: ['Confirmar', ''], desmarcar_horario: ['Desmarcar', ''],
  cadastrar_paciente: ['Cadastrar', ''], corrigir_cadastro: ['Corrigir o cadastro de', ''], anotar_contato: ['Pôr', ' nos contatos'],
};
/** O pedido numa frase, em três partes: o nome vai em destaque no meio. */
export function frase(p: PedidoIa, quando: (t: Instante) => string): [string, string, string] {
  const [antes, depois] = VERBO[p.ferramenta] ?? [p.titulo, ''];
  return [antes, p.quem ?? 'alguém', p.quando ? `, ${quando(p.quando)}` : depois];
}
const CAMPO: Record<string, string> = {
  nome: 'Nome', nome_social: 'Nome social', nascimento: 'Nascimento', cpf: 'CPF', telefone: 'Telefone', email: 'E-mail', convenio: 'Convênio', convenio_validade: 'Convênio vale até', carteirinha: 'Carteirinha', origem: 'De onde veio', interesse: 'O que procura', nota: 'Observação', motivo: 'Motivo', situacao: 'Situação',
};
const SITUACAO: Record<string, string> = { marcado: 'A confirmar', confirmado: 'Confirmado', chegou: 'Já chegou', atendimento: 'Em atendimento', finalizado: 'Atendido', faltou: 'Faltou', cancelado: 'Desmarcado' };
export const campo = (c: string): string => CAMPO[c] ?? c.charAt(0).toUpperCase() + c.slice(1).replaceAll('_', ' ');
export function valor(c: string, v: unknown): string {
  if (v === null || v === undefined || v === '') return '';
  const t = String(v);
  if (c === 'situacao') return SITUACAO[t] ?? t;
  if (c === 'telefone') return telefone(t);
  if (c === 'cpf') return cpf(t);
  return /^\d{4}-\d{2}-\d{2}$/.test(t) ? diaCheio(t) : t;
}
/** O que a pessoa pode acertar antes de aprovar. A situação é o próprio pedido: ou aprova, ou recusa. */
export const acerta = (p: PedidoIa): string[] =>
  p.ferramenta === 'marcar_horario' || p.ferramenta === 'confirmar_horario' ? [] : p.mudancas.map((m) => m.campo).filter((c) => c !== 'situacao');
/** Quanto falta para vencer. Vazio enquanto há folga. */
export function prazo(vence: Instante, agora: number): string {
  const m = Math.ceil((Date.parse(vence) - agora) / 60_000);
  if (m <= 0) return 'Venceu';
  return m < 60 ? `Vence em ${m} min` : m < 360 ? `Vence em ${Math.round(m / 60)} h` : '';
}
export const FIM: Record<PedidoIa['situacao'], string> = { espera: 'Esperando', aprovado: 'Aprovado', recusado: 'Recusado', vencido: 'Venceu sem resposta', desfeito: 'Aprovado e desfeito' };

export type Reage = 'responde' | 'espera' | 'faz' | 'nao_faz' | 'nao_alcanca';
export const REAGE: Record<Reage, string> = { responde: 'Responde', espera: 'Espera o seu sim', faz: 'Faz na hora', nao_faz: 'Só lê, não faz', nao_alcanca: 'Não alcança' };
/** Contato novo não tem passo no histórico, e por isso nunca é feito sem alguém ver. */
const FRASES: { t: string; pede: string[]; muda?: boolean; semVolta?: boolean }[] = [
  { t: 'Quem ainda não confirmou amanhã?', pede: ['agenda.ler'] },
  { t: 'Marque a Vera no primeiro horário livre de quinta.', pede: ['agenda.ler', 'agenda.marcar'], muda: true },
  { t: 'Qual o telefone de quem vem às 10h?', pede: ['agenda.ler', 'pacientes.ler'] },
  { t: 'Corrija o telefone de quem vem às 10h.', pede: ['agenda.ler', 'pacientes.ler', 'pacientes.gravar'], muda: true },
  { t: 'Anote este contato que chegou por e-mail.', pede: ['contatos.gravar'], muda: true, semVolta: true },
  { t: 'Quanto entrou ontem?', pede: ['dinheiro.ler'] },
  { t: 'Que notas a clínica recebeu este mês?', pede: ['opinioes.ler'] },
];
/** O que esta IA faria com cada frase, do jeito que a pessoa está marcando. */
export const ensaio = (alcance: string[], modo: Modo): { t: string; r: Reage }[] =>
  FRASES.map((f) => ({ t: f.t, r: !f.pede.every((a) => alcance.includes(a)) ? 'nao_alcanca' : !f.muda ? 'responde' : modo === 'le' ? 'nao_faz' : modo === 'faz' && !f.semVolta ? 'faz' : 'espera' }));

export interface Programa { id: string; nome: string; /** Entra pela tela de consentimento: só precisa do endereço. */ entra: boolean; passos: string[]; cola?: (endereco: string, chave: string) => { nome: string; valor: string } }
export const PROGRAMAS: Programa[] = [
  { id: 'claude', nome: 'Claude', entra: true, passos: ['No Claude, abra Configurações e depois Conectores.', 'Escolha Adicionar conector personalizado e cole o endereço.', 'Toque em Conectar. A Silvea abre e pergunta o que o Claude alcança.'] },
  { id: 'chatgpt', nome: 'ChatGPT', entra: true, passos: ['No ChatGPT, abra Configurações e depois Apps e conectores.', 'Em Avançado, ligue o modo de desenvolvedor. Depois escolha Criar e cole o endereço.', 'Na autenticação, escolha OAuth. A Silvea abre e pergunta o que o ChatGPT alcança.'] },
  { id: 'claude-code', nome: 'Claude Code', entra: true, passos: ['Rode a linha abaixo no terminal.', 'Dentro do Claude Code, escreva /mcp e escolha silvea.', 'O navegador abre a Silvea e pergunta o que ele alcança.'], cola: (e) => ({ nome: 'Linha para o terminal', valor: `claude mcp add --transport http silvea ${e}` }) },
  { id: 'cursor', nome: 'Cursor', entra: false, passos: ['No Cursor, abra as configurações de MCP e escolha adicionar um servidor.', 'Cole o texto abaixo no arquivo mcp.json que ele abre.', 'Salve. A Silvea aparece na lista com as ferramentas que você deixou.'], cola: (e, k) => ({ nome: 'Texto para o mcp.json', valor: JSON.stringify({ mcpServers: { silvea: { url: e, headers: { Authorization: `Bearer ${k}` } } } }, null, 2) }) },
  { id: 'outro', nome: 'Outro programa', entra: false, passos: ['Procure no programa onde se liga um servidor MCP por HTTP.', 'Cole o endereço.', 'Ponha a chave no cabeçalho Authorization, depois da palavra Bearer.'] },
];
