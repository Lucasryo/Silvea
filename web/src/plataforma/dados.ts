import type { ClinicaDaPlataforma, Plano, RegistroPlataforma, SituacaoClinica } from '../gestao/tipos';
import { pede } from '../nucleo/api';
import { reais } from '../nucleo/dinheiro';
import { alta, diaFalado, partes } from '../nucleo/tempo';
import { lista, primeiro, semAcento } from '../nucleo/texto';

export const FUSO = Intl.DateTimeFormat().resolvedOptions().timeZone;
/** O que acontece em cada passo, dito para quem conduz a chegada da clínica. */
export const PASSOS = ['Dados da clínica', 'Módulos escolhidos', 'Dados do sistema antigo', 'Equipe dentro', 'Primeiro dia acompanhado'];
export const SITUACAO: Record<SituacaoClinica, { t: string; tom: string }> = {
  atencao: { t: 'Pede atenção', tom: 'atencao' },
  implantacao: { t: 'Chegando', tom: '' },
  ativa: { t: 'Ativa', tom: 'feito' },
  suspensa: { t: 'Suspensa', tom: 'critico' },
  encerrada: { t: 'Encerrada', tom: '' },
};
const HOJE = (agora: number): string => partes(agora, FUSO).dia;
const dias = (de: string, ate: string): number => Math.round((Date.parse(ate) - Date.parse(de)) / 86_400_000);
/** Quando alguém da clínica usou o sistema pela última vez. */
export function usou(c: Pick<ClinicaDaPlataforma, 'usada_em'>, agora: number): string {
  if (!c.usada_em) return 'Ninguém entrou';
  const d = partes(c.usada_em, FUSO).dia;
  return dias(d, HOJE(agora)) < 1 ? 'Hoje' : alta(diaFalado(d, HOJE(agora)));
}
export type Nivel = 'bem' | 'olhar' | 'mal' | 'fora';
export interface Saude { nivel: Nivel; t: string }
/**
 * O sinal mais grave primeiro, com o motivo escrito. Sai só do que a plataforma enxerga: contrato, pessoas e último uso.
 */
export function saude(c: Pick<ClinicaDaPlataforma, 'usada_em' | 'situacao' | 'desde' | 'aviso' | 'usuarios'>, ate: number | null, agora: number): Saude {
  const hoje = HOJE(agora);
  if (c.situacao === 'suspensa' || c.situacao === 'encerrada') return { nivel: 'fora', t: c.aviso ?? 'Só leitura' };
  if (c.situacao === 'atencao') return { nivel: 'mal', t: c.aviso ?? 'Marcada para acompanhar' };
  const parada = c.usada_em ? dias(partes(c.usada_em, FUSO).dia, hoje) : null;
  const casa = dias(c.desde, hoje);
  if (c.situacao === 'ativa' && parada === null) return { nivel: 'mal', t: 'Ninguém entrou ainda' };
  if (c.situacao === 'ativa' && parada! >= 4) return { nivel: 'mal', t: `Ninguém entra há ${parada} dias` };
  if (parada === null && casa >= 2) return { nivel: 'olhar', t: `Convite sem uso há ${casa} dias` };
  if (c.situacao === 'implantacao' && casa > 21) return { nivel: 'olhar', t: `Chegando há ${casa} dias` };
  if (ate !== null && c.usuarios >= ate) return { nivel: 'olhar', t: 'Plano cheio, falta lugar para mais gente' };
  if (c.situacao === 'ativa' && c.usuarios < 2) return { nivel: 'olhar', t: 'Só uma pessoa usa' };
  return { nivel: 'bem', t: parada === null ? 'Convite enviado' : 'Vai bem' };
}
const PIOR: Nivel[] = ['mal', 'olhar', 'bem', 'fora'];
export const pior = (a: Saude, b: Saude): number => PIOR.indexOf(a.nivel) - PIOR.indexOf(b.nivel);
/** O recado que a primeira pessoa da clínica recebe. Tudo que ela precisa para entrar, e nada além. */
export function convite(d: { nome: string; responsavel: string; endereco: string; email: string; senha: string }): string {
  return `${primeiro(d.responsavel)}, a Silvea da ${d.nome} está pronta.\n\nEntre em ${d.endereco}\nE-mail: ${d.email}\nSenha: ${d.senha}\n\nNa primeira vez, seis passos montam a sua agenda: dados da clínica, salas, quem atende, preços, pacientes e o primeiro horário marcado. Dá para parar e continuar depois.\n\nAo entrar, a Silvea pede uma senha que só você sabe.`;
}
export const slugDe = (nome: string): string => semAcento(nome).replace(/^(clinica|consultorio) (?=\S)/, '').replace(/[^a-z0-9]+/g, '-').slice(0, 40).replace(/^-+|-+$/g, '');
/** O endereço das clínicas é o deste painel, sem o `painel`. */
export const enderecoDe = (slug: string): string => `${slug}.${location.host.replace(/^painel\./, '')}`;
export const linkDe = (slug: string): string => `${location.protocol}//${enderecoDe(slug)}`;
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
