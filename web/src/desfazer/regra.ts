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
  ajustar_repasse: '/repasses', fechar_mes: '/repasses', reabrir_mes: '/repasses',
  ver_regras: '/regras', abrir_modulos: '/modulos', abrir_item: '/estoque', contar: '/estoque',
  mensagem: '/interno', recado: '/interno', abrir_canal: '/interno',
};
/** Quando não dá para voltar, para onde ir. Vazio é só o texto, sem botão. */
export const lugarDe = (acao: string): string => LUGARES[acao] ?? '';

/** Separa o que veio depois do ponto em que a pessoa soltou o tempo. */
export function parte(l: PassoNaLista[], corte: number | null): { depois: PassoNaLista[]; antes: PassoNaLista[] } {
  if (corte === null) return { depois: [], antes: l };
  return { depois: l.filter((p) => Date.parse(p.quando) >= corte), antes: l.filter((p) => Date.parse(p.quando) < corte) };
}
