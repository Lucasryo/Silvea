/** O dia inventado da vitrine. Nada daqui sai da página nem veio de clínica de verdade. */
import type { ContaPar, LinhaBanco, Par } from '../caixa/extrato';
import { semAcento } from '../nucleo/texto';

export interface Quem { id: string; nome: string; cor: string }
export const EQUIPE: Quem[] = [
  { id: 'marina', nome: 'Dra. Marina Falcão', cor: 'var(--pasta-1)' },
  { id: 'davi', nome: 'Dr. Davi Arantes', cor: 'var(--pasta-2)' },
  { id: 'lia', nome: 'Dra. Lia Prado', cor: 'var(--pasta-4)' },
];
export interface Horario { id: string; nome: string; prof: string; de: number; dura: number; tipo: string }
const h = (id: string, nome: string, prof: string, hora: number, min: number, dura: number, tipo = 'Consulta'): Horario => ({ id, nome, prof, de: hora * 60 + min, dura, tipo });
export const HORARIOS: Horario[] = [
  h('rosa', 'Rosa Amaral', 'marina', 8, 15, 30, 'Retorno'),
  h('livia', 'Lívia Monteiro', 'marina', 9, 0, 45),
  h('nair', 'Nair Coelho', 'marina', 10, 15, 30),
  h('caio', 'Caio Bastos', 'marina', 11, 15, 30, 'Retorno'),
  h('joana', 'Joana Tavares', 'davi', 8, 0, 45),
  h('pedro', 'Pedro Vidal', 'davi', 9, 15, 45, 'Procedimento'),
  h('alice', 'Alice Bandeira', 'davi', 10, 45, 30, 'Retorno'),
  h('selma', 'Selma Duarte', 'lia', 8, 30, 45),
  h('otavio', 'Otávio Senna', 'lia', 9, 45, 30, 'Retorno'),
  h('angela', 'Ângela Moura', 'lia', 11, 0, 45),
  h('bruno', 'Bruno Lacerda', 'marina', 14, 0, 45),
  h('artur', 'Artur Lins', 'marina', 15, 15, 30),
  h('ursula', 'Úrsula Viana', 'davi', 13, 30, 60, 'Procedimento'),
  h('teresa', 'Teresa Nunes', 'davi', 15, 0, 45),
  h('cida', 'Cida Ramos', 'davi', 16, 30, 30, 'Retorno'),
  h('hugo', 'Hugo Peres', 'lia', 14, 15, 30),
  h('noemi', 'Noemi Luz', 'lia', 16, 0, 60),
];
/** A manhã que aparece na grade, de 15 em 15 minutos. */
export const MANHA = { de: 480, ate: 720 };
/** O dia inteiro, na linha do alto. */
export const DIA = { de: 450, ate: 1140 };

/** Quem já ocupa este pedaço da coluna. */
export const choque = (v: Horario[], c: Horario, prof: string, de: number): Horario | null => v.find((x) => x.id !== c.id && x.prof === prof && x.de < de + c.dura && x.de + x.dura > de) ?? null;
/** Os inícios livres de uma coluna, um a cada quarto de hora. */
export function vagas(v: Horario[], c: Horario, prof: string): number[] {
  const r: number[] = [];
  for (let m = MANHA.de; m + c.dura <= MANHA.ate; m += 15) if (!choque(v, c, prof, m) && !(prof === c.prof && m === c.de)) r.push(m);
  return r;
}

/** Relógio e rolagem são a mesma coisa: cada cena tem a sua hora, e entre duas o tempo corre por igual. */
export interface No { min: number; topo: number }
export function minutoEm(nos: No[], y: number): number {
  const i = nos.findLastIndex((n) => n.topo <= y);
  if (i < 0) return nos[0]!.min;
  const [a, b] = [nos[i]!, nos[i + 1]];
  return b ? a.min + ((y - a.topo) / Math.max(1, b.topo - a.topo)) * (b.min - a.min) : a.min;
}
export function lugarDe(nos: No[], min: number): number {
  const i = Math.max(0, nos.findLastIndex((n) => n.min <= min));
  const [a, b] = [nos[i]!, nos[i + 1]];
  return b ? a.topo + ((min - a.min) / Math.max(1, b.min - a.min)) * (b.topo - a.topo) : a.topo;
}

export const TEXTO = `Queixa
Acompanha pressão alta. Dor no joelho direito há duas semanas, pior na escada.

Exame
Pressão 130 por 80, sentada. Joelho sem inchaço.

Conduta
Prescrevo losartana 50 mg, 1 comprimido pela manhã.
Retorno em 30 dias.

Orientações
Medir a pressão duas vezes por semana.`;
export const COM_LOSARTANA = 'Prescrevo losartana 50 mg, 1 comprimido pela manhã.';
export const COM_AMOXICILINA = 'Prescrevo amoxicilina 500 mg, 1 cápsula de 8 em 8 horas por 7 dias.';
/** Nair tem alergia a penicilina. Aqui bastam os nomes mais comuns da família; no sistema a conferência é do servidor. */
export const daFamilia = (remedio: string): boolean => /penicilina|amoxicilina|ampicilina|oxacilina/.test(semAcento(remedio));

export const OFX = `<OFX><BANKTRANLIST>
<STMTTRN><DTPOSTED>20261221<TRNAMT>-2800.00<FITID>1<MEMO>DEBITO AUT ALUGUEL SALA
<STMTTRN><DTPOSTED>20261221<TRNAMT>320.00<FITID>2<MEMO>PIX RECEBIDO NAIR COELHO
<STMTTRN><DTPOSTED>20261221<TRNAMT>600.00<FITID>3<MEMO>PIX RECEBIDO ROSA AMARAL
<STMTTRN><DTPOSTED>20261221<TRNAMT>189.00<FITID>4<MEMO>TED CREDITO EM CONTA
<STMTTRN><DTPOSTED>20261221<TRNAMT>-35.90<FITID>5<MEMO>TARIFA PACOTE MENSAL
</BANKTRANLIST></OFX>`;
export interface ContaAberta extends ContaPar { valor: number; paga?: boolean }
const c = (id: string, nome: string | null, descricao: string, valor: number, vence_em: string): ContaAberta => ({ id, nome, descricao, valor, vence_em, versao: 1 });
export const CONTAS: ContaAberta[] = [
  c('rosa', 'Rosa Amaral', 'Fisioterapia, 1 de 3', 60_000, '2026-12-20'),
  c('teresa', 'Teresa Nunes', 'Plano, dezembro', 18_900, '2026-12-20'),
  c('nair', 'Nair Coelho', 'Consulta', 32_000, '2026-12-21'),
  c('aluguel', null, 'Aluguel da sala', -280_000, '2026-12-21'),
  c('ursula', 'Úrsula Viana', 'Plano, dezembro', 18_900, '2026-12-21'),
];
/** A mesma ideia do servidor, em pequeno: valor igual e nome igual é certo; valor igual em mais de uma conta, a pessoa escolhe. */
export function acha(l: LinhaBanco, contas: ContaAberta[]): Par {
  const t = semAcento(l.texto);
  const par = (jeito: Par['jeito'], porque: string, opcoes: ContaAberta[]): Par => ({ id: l.id, jeito, porque, forma: 'pix', opcoes });
  const iguais = contas.filter((x) => x.valor === l.valor);
  const nome = iguais.find((x) => semAcento(x.nome ?? x.descricao).split(' ').filter((p) => p.length > 3).every((p) => t.includes(p)));
  if (nome) return nome.paga ? par('ja', 'Já estava no caixa', [nome]) : par('certo', 'Mesmo nome e mesmo valor', [nome]);
  if (iguais.length > 1) return par('duvida', `${iguais.length} contas com este valor`, iguais);
  return iguais[0] ? par('provavel', 'Mesmo valor', iguais) : par('sem', 'Ninguém esperava', []);
}
