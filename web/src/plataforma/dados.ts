import type { ClinicaDaPlataforma, Plano, RegistroPlataforma, SituacaoClinica } from '../gestao/tipos';
import { pede } from '../nucleo/api';
import { reais } from '../nucleo/dinheiro';
import { diaFalado, partes } from '../nucleo/tempo';
import { lista, plural, semAcento } from '../nucleo/texto';

export const FUSO = Intl.DateTimeFormat().resolvedOptions().timeZone;
/** O que acontece em cada passo, dito para quem conduz a chegada da clínica. */
export const PASSOS = ['Dados e marca', 'Módulos escolhidos', 'Dados do sistema antigo', 'Equipe dentro', 'Primeiro dia acompanhado'];
export const SITUACAO: Record<SituacaoClinica, { t: string; varias: string; tom: string }> = {
  atencao: { t: 'Precisa de atenção', varias: 'pedindo atenção', tom: 'atencao' },
  implantacao: { t: 'Em implantação', varias: 'em implantação', tom: '' },
  ativa: { t: 'Ativa', varias: 'ativas', tom: 'feito' },
  suspensa: { t: 'Suspensa', varias: 'suspensas', tom: 'critico' },
  encerrada: { t: 'Encerrada', varias: 'encerradas', tom: '' },
};
export type Somas = Record<SituacaoClinica, number>;
/** O título é a notícia: quantas são e quem espera por você. */
export function noticia(s: Somas, casas: ClinicaDaPlataforma[]): { titulo: string; sub: string } {
  const total = Object.values(s).reduce((a, b) => a + b, 0);
  if (!total) return { titulo: 'Nenhuma clínica ainda.', sub: 'Crie a primeira. Leva dois minutos.' };
  const pede = casas.filter((c) => c.situacao === 'atencao');
  const resto = pede.length === 1 ? ` ${pede[0]!.nome} precisa de você.` : pede.length ? ` ${pede.length} precisam de você.` : ' Ninguém espera por você.';
  const sub = (Object.keys(SITUACAO) as SituacaoClinica[]).filter((k) => s[k]).map((k) => `${s[k]} ${s[k] === 1 ? { ativa: 'ativa', suspensa: 'suspensa', encerrada: 'encerrada', atencao: 'pedindo atenção', implantacao: 'em implantação' }[k] : SITUACAO[k].varias}`);
  return { titulo: `${plural(total, 'clínica', 'clínicas')}.${resto}`, sub: `${lista(sub)[0]!.toUpperCase()}${lista(sub).slice(1)}.` };
}
/** Faz tempo que ninguém entra: é o primeiro sinal de que algo não vai bem. */
export function uso(c: Pick<ClinicaDaPlataforma, 'usada_em' | 'situacao'>, agora: number): { t: string; parada: boolean } {
  if (!c.usada_em) return { t: 'Ninguém entrou ainda', parada: false };
  const hoje = partes(agora, FUSO).dia;
  const dias = Math.round((Date.parse(hoje) - Date.parse(partes(c.usada_em, FUSO).dia)) / 86_400_000);
  if (dias < 1) return { t: 'Usada hoje', parada: false };
  const parada = dias >= 4 && c.situacao === 'ativa';
  return { t: parada ? `Parada há ${dias} dias` : `Usada ${diaFalado(partes(c.usada_em, FUSO).dia, hoje).toLowerCase()}`, parada };
}
export const slugDe = (nome: string): string => semAcento(nome).replace(/^(clinica|consultorio) (?=\S)/, '').replace(/[^a-z0-9]+/g, '-').slice(0, 40).replace(/^-+|-+$/g, '');
/** O endereço das clínicas é o deste painel, sem o `painel`. */
export const enderecoDe = (slug: string): string => `${slug}.${location.host.replace(/^painel\./, '')}`;
export type Mudanca = Partial<{ plano: string; situacao: SituacaoClinica; passo: number; area: string; responsavel: string; aviso: string }>;
export const muda = (c: ClinicaDaPlataforma, m: Mudanca): Promise<ClinicaDaPlataforma> => pede('PATCH', `/plataforma/clinicas/${c.id}`, { versao: c.versao, ...m }, { repete: false });

interface Foto { plano?: string; situacao?: SituacaoClinica; passo?: number; aviso?: string | null }
/** O que cada registro conta. A mudança de contrato diz só o que mudou. */
export function conta(r: RegistroPlataforma, planos: Plano[]): string {
  const d = (r.detalhe ?? {}) as { slug?: string; plano?: string; de?: Foto; para?: Foto };
  const plano = (id?: string): string => planos.find((p) => p.id === id)?.nome ?? id ?? '';
  if (r.acao === 'entrou') return 'entrou na plataforma';
  if (r.acao === 'saiu') return 'saiu da plataforma';
  if (r.acao === 'criou_clinica') return `criou a clínica, no plano ${plano(d.plano)}`;
  if (r.acao === 'trocou_senha_inicial') return 'sorteou outra senha inicial';
  if (r.acao === 'mudou_contrato' && d.de && d.para) {
    const { de, para } = d as { de: Foto; para: Foto };
    const m: string[] = [];
    if (de.situacao !== para.situacao) m.push(`passou de ${SITUACAO[de.situacao!].t.toLowerCase()} para ${SITUACAO[para.situacao!].t.toLowerCase()}`);
    if (de.plano !== para.plano) m.push(`trocou o plano ${plano(de.plano)} por ${plano(para.plano)}`);
    if (de.passo !== para.passo && de.situacao === para.situacao) m.push(`foi para o passo ${para.passo}, ${PASSOS[para.passo! - 1]!.toLowerCase()}`);
    if (!m.length) m.push(de.aviso !== para.aviso ? 'mudou o aviso' : 'mudou o cadastro');
    return lista(m);
  }
  return r.acao.replaceAll('_', ' ');
}
export const precoDe = (p: Plano | undefined): string => (p ? `${reais(p.preco)} por mês` : '');
