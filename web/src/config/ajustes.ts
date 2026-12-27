import { pal } from '../areas/palavras.svelte';
import { casa } from '../menu/frase';
import { sessao } from '../nucleo/sessao.svelte';

/** Cada ajuste como a clínica fala dele: o nome curto, o que ele muda e outras palavras para achar. */
export interface DizAjuste { nome: string; diz: string; valor: (v: string | number) => string; busca: string; grupo: 'Rotina' | 'Receita' | 'Dados'; /** Sem este módulo o ajuste não muda nada. */ modulo?: string }
const plural = (um: string, mais: string) => (v: string | number): string => `${v} ${Number(v) === 1 ? um : mais}`;
const min = plural('minuto', 'minutos');
const dias = plural('dia', 'dias');
const vias = plural('via', 'vias');
export const AJUSTES: Record<string, DizAjuste> = {
  desconto_livre: { nome: 'Desconto livre', diz: 'Acima disso, a gerência aprova o orçamento.', valor: (v) => `${(Number(v) / 100).toLocaleString('pt-BR')}%`, busca: 'dinheiro orcamento aprovar aprovacao', grupo: 'Rotina' },
  falta_min: { nome: 'Tempo até sugerir a falta', diz: 'Passou disso sem chegar, a agenda pergunta se a pessoa faltou.', valor: min, busca: 'atraso agenda', grupo: 'Rotina' },
  confirma_ate: { nome: 'Hora limite da confirmação', diz: 'No dia de trabalho anterior. Quem não respondeu até lá sobe na fila e pede uma decisão.', valor: (v) => `${v}h`, busca: 'confirmar agenda falta mensagem', grupo: 'Rotina' },
  parado_min: { nome: 'Tela travada sozinha', diz: 'Computador parado por esse tempo cobre tudo e pede o PIN de quem estava.', valor: min, busca: 'seguranca bloqueio computador senha', grupo: 'Rotina' },
  papel: { nome: 'Tamanho do papel', get diz() { return `Vale para ${pal.receita ? 'receita, documento' : 'documento'} e recibo.`; }, valor: (v) => String(v).toUpperCase(), busca: 'impressora impressao folha', grupo: 'Rotina' },
  horario_mensagens: { nome: 'Horário das mensagens', diz: 'Fora dele, a mensagem espera.', valor: (v) => (v === '8a18' ? 'Das 8h às 18h' : v === '8a20' ? 'Das 8h às 20h' : String(v)), busca: 'whatsapp celular', grupo: 'Rotina' },
  mensagens_semana: { nome: 'Mensagens por pessoa', diz: 'Em sete dias, somando tudo. Passou disso, as rotinas esperam.', valor: (v) => `${v} por semana`, busca: 'whatsapp limite freio rotina exagero', grupo: 'Rotina', modulo: 'rotinas' },
  mensagens_dia: { nome: 'Mensagens das rotinas por dia', diz: 'Na clínica inteira. O resto espera o dia virar.', valor: (v) => `Até ${v} por dia`, busca: 'whatsapp limite freio teto', grupo: 'Rotina', modulo: 'rotinas' },
  rotinas: { nome: 'Rotinas', diz: 'Parar segura tudo, até o que já estava na fila.', valor: (v) => (v === 'paradas' ? 'Paradas' : 'Andando'), busca: 'automatico parar ligar regra', grupo: 'Rotina', modulo: 'rotinas' },
  receita_dias_simples: { nome: 'Validade da receita comum', diz: 'Sem prazo, a folha não escreve validade.', valor: (v) => (Number(v) ? dias(v) : 'Sem prazo'), busca: 'prazo vencimento', grupo: 'Receita' },
  receita_dias_antibiotico: { nome: 'Validade do antibiótico', diz: 'Confira a regra da sua cidade com o farmacêutico.', valor: dias, busca: 'prazo vencimento receita', grupo: 'Receita' },
  receita_dias_controle: { nome: 'Validade do controle especial', diz: 'Confira a regra da sua cidade com o farmacêutico.', valor: dias, busca: 'prazo vencimento receita controlado', grupo: 'Receita' },
  receita_vias_antibiotico: { nome: 'Vias do antibiótico', diz: 'Quantas folhas saem na impressora.', valor: vias, busca: 'copia impressao receita', grupo: 'Receita' },
  receita_vias_controle: { nome: 'Vias do controle especial', diz: 'Quantas folhas saem na impressora.', valor: vias, busca: 'copia impressao receita controlado', grupo: 'Receita' },
  encarregado_dados: { nome: 'Encarregado dos dados', diz: 'Quem a pessoa procura para falar dos dados dela.', valor: (v) => String(v) || 'Ninguém ainda', busca: 'lgpd privacidade pessoais', grupo: 'Dados' },
};
/** O que chegar novo do servidor aparece com o nome dele, sem esperar a tela. */
export const dizAjuste = (chave: string, nome = chave): DizAjuste => AJUSTES[chave] ?? { nome, diz: '', valor: (v) => String(v), busca: '', grupo: 'Rotina' };

/** Prazo e via de receita só interessam a quem receita, e freio de rotina, a quem tem rotina. */
export const cabe = (x: DizAjuste): boolean => (x.grupo !== 'Receita' || pal.receita) && (!x.modulo || sessao.tem(x.modulo));

/** Os lugares desta casa que não têm tela própria, para a busca levar direto ao ponto. */
export interface Achado { t: string; para: string }
const PONTOS: (Achado & { busca: string })[] = [
  { t: 'Horário da clínica', para: '/configuracoes?em=semana', busca: 'abre fecha funciona segunda terca quarta quinta sexta sabado domingo expediente' },
  { t: 'Feriados e recessos', para: '/configuracoes?em=feriados', busca: 'folga natal fechar dia carnaval' },
];
export function achaAjuste(texto: string, valem?: ReadonlySet<string>): Achado[] {
  if (!texto.trim()) return [];
  const a = Object.entries(AJUSTES).filter(([k, x]) => (!valem || valem.has(k)) && cabe(x)).map(([k, x]) => ({ t: x.nome, para: `/configuracoes?em=${k}`, busca: `${x.diz} ${x.busca}` }));
  return [...PONTOS, ...a].filter((x) => casa(`${x.t} ${x.busca}`, texto)).map(({ t, para }) => ({ t, para }));
}
