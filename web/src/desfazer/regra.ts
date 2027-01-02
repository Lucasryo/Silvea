/** O que o servidor conta sobre um passo, e as contas que a tela faz com isso. Sem tela aqui dentro. */
export type Peso = 'leve' | 'motivo' | 'forte';
/** Vem no cabeçalho `x-passo` de toda escrita. */
export interface PassoFeito { id: string; titulo: string; peso: Peso; pode: boolean; desfaz?: string | null; refaz?: string | null; original?: string | null }
export interface PassoNaLista {
  id: string;
  quando: string;
  hora: string;
  /** Nulo é o paciente, pelo celular. */
  quem: string | null;
  titulo: string;
  /** De quanto para quanto, já em frase. Vazio quando o título diz tudo. */
  detalhe?: string | null;
  alvo: string;
  alvo_id: string | null;
  acao: string;
  peso: Peso | null;
  pode_desfazer: boolean;
  pode_refazer: boolean;
  desfeito: { por: string | null; hora: string; passo: string } | null;
  desfaz: string | null;
  refaz: string | null;
}
export interface Junto { id: string; frase: string; obrigatorio: boolean; pode: boolean; por_que_nao: string | null; pede: { motivo: boolean; pin: boolean } }
export interface Previa {
  versao: string;
  titulo: string;
  alvo?: string;
  quem: string | null;
  quando: string;
  peso: Peso;
  pode: boolean;
  por_que_nao: string | null;
  no_lugar: { texto: string; acao: string; id: string | null; opcoes?: { texto: string; em: unknown }[] } | null;
  volta: string[];
  fica: string[];
  junto: Junto[];
  pede: { motivo: boolean; pin: boolean };
}

export function leCabecalho(v: string | null): PassoFeito | null {
  if (!v) return null;
  try {
    const p = JSON.parse(decodeURIComponent(v)) as PassoFeito;
    return p.id && p.titulo ? p : null;
  } catch {
    return null;
  }
}

/** Leve, sozinho e sem nada que a pessoa precise ler antes: volta com um toque só. */
export const semPergunta = (p: Previa): boolean => p.pode && !p.pede.motivo && !p.pede.pin && !p.junto.length && !p.fica.length;

/** O que a pessoa marcou também conta: juntar um pagamento a uma chegada passa a pedir o PIN. */
export function oQuePede(p: Previa, marcados: ReadonlySet<string>): { motivo: boolean; pin: boolean } {
  const vai = p.junto.filter((j) => j.obrigatorio || marcados.has(j.id));
  return { motivo: p.pede.motivo || vai.some((j) => j.pede.motivo), pin: p.pede.pin || vai.some((j) => j.pede.pin) };
}

/** O que fica, já sem o "marque para voltar junto" de quem a pessoa acabou de marcar: com o dinheiro indo junto, ele não continua no caixa. */
export const oQueFica = (p: Previa, marcados: ReadonlySet<string>): string[] =>
  p.junto.every((j) => !j.pode || j.obrigatorio || marcados.has(j.id)) ? p.fica.filter((t) => !t.endsWith('marque o recebimento para voltar junto.')) : p.fica;

const LUGARES: Record<string, string> = {
  adendo: '/atendimento', mover_atendimento: '/atendimento', abrir_atendimento: '/atendimento',
  marcar: '/agenda', ver_agenda: '/agenda',
  devolver: '/caixa', abrir_caixa: '/caixa', dar_recibo: '/caixa', cancelar_recibo: '/notas?ver=recibos',
  cancelar_nota: '/notas', corrigir_nota: '/notas', emitir_nota: '/notas', fazer_nota: '/notas', recolher_nota: '/notas', ver_notas: '/notas',
  fechar_caixa: '/caixa', abrir_lancamento: '/caixa', ajustar_repasse: '/repasses', fechar_mes: '/repasses', reabrir_mes: '/repasses',
  ver_regras: '/regras', abrir_modulos: '/modulos', abrir_item: '/estoque', contar: '/estoque',
  mensagem: '/interno', recado: '/interno', abrir_canal: '/interno',
  corrigir_leitura: '/vigilancia/temperatura', abrir_aparelho: '/vigilancia/temperatura', abrir_lote: '/vigilancia/esterilizacao', novo_lote: '/vigilancia/esterilizacao',
};
/** O que só o financeiro faz: a recepção chegaria a uma tela que não abre para ela. */
const DO_FINANCEIRO = ['cancelar_recibo', 'cancelar_nota', 'corrigir_nota', 'recolher_nota', 'abrir_caixa', 'abrir_lancamento', 'fechar_caixa', 'ver_notas'];
/** Se a pessoa alcança o que o cartão propõe no lugar. Sem isto, o botão levaria para o Hoje e nada aconteceria. */
export const alcanca = (acao: string, pode: (p: 'EditarFinanceiro' | 'VerFinanceiro') => boolean): boolean => !DO_FINANCEIRO.includes(acao) || pode(/^(?:abrir|ver)_/.test(acao) ? 'VerFinanceiro' : 'EditarFinanceiro');
/** O que "Tirar de uso" muda, direto do cartão: a lista para achar a versão e a rota da coisa. */
export const TIRA: Record<string, { lista: string; rota: string }> = {
  abrir_item: { lista: '/estoque', rota: '/estoque/itens' },
  abrir_aparelho: { lista: '/aparelhos', rota: '/aparelhos' },
};
/** Motivos de um toque, no assunto do passo: do estoque não se diz que a pessoa mudou de ideia. */
export function motivosDe(alvo: string | undefined, outra: string): string[] {
  const sem = 'Toquei sem querer';
  if (alvo === 'estoque') return [sem, 'Quantidade errada', 'Era outro item'];
  if (alvo === 'usuario') return [sem, 'Era outra pessoa da equipe', 'Mudou o combinado'];
  if (['caixa', 'extrato', 'pix'].includes(alvo ?? '')) return [sem, 'Valor errado', 'Forma errada', 'Era outra conta'];
  if (['repasse', 'custo', 'recibo', 'nota', 'convenio', 'glosa', 'meta', 'receita_saude'].includes(alvo ?? '')) return [sem, 'Valor errado', 'Era outra conta'];
  if (['aparelho', 'leitura', 'ocorrencia', 'roteiro', 'roteiro_respondido', 'papel_da_casa', 'ciclo', 'pacote', 'uso_de_pacote', 'modulo', 'ajuste', 'regra', 'clinica', 'bloqueio', 'sala', 'equipamento', 'tipo', 'procedimento', 'motivo', 'convenio_servico', 'mural', 'canal', 'tarefa', 'passagem', 'rdo'].includes(alvo ?? '')) return [sem, 'Preenchi errado', 'Mudou o combinado'];
  return [sem, `Era ${outra}`, 'A pessoa mudou de ideia'];
}
/** Quando não dá para voltar, para onde ir. Vazio é só o texto, sem botão. */
export const lugarDe = (acao: string): string => LUGARES[acao] ?? '';

