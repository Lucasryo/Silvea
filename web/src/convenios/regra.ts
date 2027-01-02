import { reais } from '../nucleo/dinheiro';
import { diaCheio, diaCurto } from '../nucleo/tempo';
import { plural, semAcento } from '../nucleo/texto';
import type { Centavos, Dia } from '../nucleo/tipos';
import type { Aviso, AVincular, Conta, Ficha, Glosa, Linha, LinhaDele, Motivo, Numeros, Parada, Solta } from './tipos';

export const PARADAS: Parada[] = ['feito', 'enviado', 'negado', 'pago'];
export const NOME: Record<Parada, string> = { feito: 'Feito', enviado: 'Enviado', negado: 'Negado', pago: 'Pago' };
export const MOTIVOS: { v: Motivo; t: string }[] = [
  { v: 'falta_senha', t: 'Faltou a senha' }, { v: 'senha_vencida', t: 'Senha vencida' }, { v: 'carteirinha', t: 'Carteirinha' },
  { v: 'dados', t: 'Dado errado na guia' }, { v: 'fora_do_prazo', t: 'Fora do prazo' }, { v: 'papel', t: 'Faltou papel' },
  { v: 'nao_cobre', t: 'Contrato não cobre' }, { v: 'repetido', t: 'Já cobrado' }, { v: 'outro', t: 'Outro' },
];
/** Zero é que ninguém disse quanto o convênio paga, e não que ele paga nada. */
export const combinado = (v: Centavos): string => (v ? reais(v) : 'falta o valor');
export const motivo = (m: Motivo): string => (m === 'pagou_menos' ? 'Pagou a menos' : (MOTIVOS.find((x) => x.v === m)?.t ?? 'Outro'));
export type Tom = '' | 'atencao' | 'critico';
export interface Dito { t: string; tom: Tom }

/** O que emperrou numa parada, em uma linha. O que já passou vem antes do que está perto. */
export function emperrou(l: Linha, p: Parada): Dito {
  const f = l.feito, e = l.enviado, g = l.negado;
  if (p === 'feito' && f?.n) {
    if (f.passou) return { t: `${plural(f.passou, 'passou', 'passaram')} do prazo de enviar`, tom: 'critico' };
    if (f.sem_senha) return { t: `${f.sem_senha} sem senha`, tom: 'atencao' };
    if (f.primeiro) return { t: `enviar até ${diaCurto(f.primeiro)}`, tom: f.perto ? 'atencao' : '' };
    if (l.dia_entrega) return { t: `entrega no dia ${l.dia_entrega}`, tom: '' };
  }
  if (p === 'enviado' && e?.n) {
    if (e.passou) return { t: `${reais(e.atrasado)} já deviam ter vindo`, tom: 'atencao' };
    if (e.primeiro) return { t: `pagam até ${diaCurto(e.primeiro)}`, tom: '' };
    return { t: 'sem prazo na ficha', tom: '' };
  }
  if (p === 'negado' && g) {
    if (g.passou) return { t: `${plural(g.passou, 'passou', 'passaram')} do prazo de contestar`, tom: 'critico' };
    if (g.sem_resposta) return { t: `${g.sem_resposta} sem resposta no prazo`, tom: 'atencao' };
    if (g.primeiro) return { t: `contestar até ${diaCurto(g.primeiro)}`, tom: g.perto ? 'atencao' : '' };
    if (g.contestado) return { t: plural(g.contestado, 'contestado', 'contestados'), tom: '' };
    if (!g.n && g.perdido) return { t: `${reais(g.perdido)} perdidos`, tom: '' };
    if (g.n) return { t: 'sem prazo na ficha', tom: '' };
  }
  if (p === 'pago' && l.pago?.ultimo) return { t: `último em ${diaCurto(l.pago.ultimo)}`, tom: '' };
  return { t: '', tom: '' };
}
/** Quão grosso é o trilho numa parada: a área cresce com o dinheiro parado ali, e o menor ainda se vê. */
export const grossura = (valor: number, maior: number): number => (maior > 0 && valor > 0 ? Math.round(4 + 10 * Math.sqrt(valor / maior)) : 3);
export const temAlgo = (l: Linha): boolean => PARADAS.some((p) => (l[p]?.n ?? 0) > 0) || Boolean(l.negado?.perdido);

/** O estado de uma linha dentro da parada. */
export function estadoDe(c: Conta, p: Parada, hoje: Dia): Dito {
  if (p === 'feito') {
    if (c.envia_ate && c.envia_ate < hoje) return { t: `Prazo foi ${diaCurto(c.envia_ate)}`, tom: 'critico' };
    if (c.sem_senha) return { t: 'Falta a senha', tom: 'atencao' };
    return { t: c.envia_ate ? `Enviar até ${diaCurto(c.envia_ate)}` : 'Pronto', tom: '' };
  }
  if (p === 'enviado') return c.paga_ate ? { t: c.paga_ate < hoje ? `Era até ${diaCurto(c.paga_ate)}` : `Até ${diaCurto(c.paga_ate)}`, tom: c.paga_ate < hoje ? 'atencao' : '' } : { t: 'Sem prazo', tom: '' };
  return { t: c.recebido_em ? diaCurto(c.recebido_em) : '', tom: '' };
}
export function prazoDa(g: Glosa): Dito {
  if (g.situacao === 'recuperada') return { t: g.recuperado < g.valor ? `Voltou ${reais(g.recuperado)}` : 'Voltou tudo', tom: '' };
  if (g.situacao === 'perdida') return { t: 'Dado por perdido', tom: '' };
  const n = g.faltam;
  if (n === null) return { t: g.situacao === 'recorrida' ? 'Esperando resposta' : 'Sem prazo na ficha', tom: '' };
  if (g.situacao === 'recorrida') return n < 0 ? { t: `Resposta atrasada ${plural(-n, 'dia', 'dias')}`, tom: 'atencao' } : { t: `Resposta em até ${plural(n, 'dia', 'dias')}`, tom: '' };
  return n < 0 ? { t: `Passou há ${plural(-n, 'dia', 'dias')}`, tom: 'critico' } : n === 0 ? { t: 'Acaba hoje', tom: 'critico' } : { t: `${n === 1 ? 'Falta' : 'Faltam'} ${plural(n, 'dia', 'dias')}`, tom: n <= 5 ? 'atencao' : '' };
}
/** "Este motivo já aconteceu 4 vezes com o Cedro", só quando se repete. */
export const repete = (g: Glosa): string =>
  g.vezes < 2 ? '' : `Este motivo já aconteceu ${g.vezes} vezes com ${g.convenio.nome} em um ano. ${g.vezes_voltou ? `Em ${g.vezes_voltou} o dinheiro voltou.` : 'Em nenhuma o dinheiro voltou ainda.'}`;

/** Um começo para a carta, só com o que está registrado. A pessoa lê, muda e assina. */
export function comecoDaCarta(g: Glosa): string {
  const senha = g.senha ? `O atendimento tinha a senha ${g.senha}, dada por este convênio.` : '';
  const envio = g.enviada_em ? `As guias foram entregues em ${diaCheio(g.enviada_em)}${g.protocolo ? `, protocolo ${g.protocolo}` : ''}.` : '';
  const POR: Partial<Record<Motivo, string>> = {
    falta_senha: senha, senha_vencida: senha, fora_do_prazo: envio, repetido: 'Cada cobrança é de um atendimento diferente, com data própria.', papel: 'Enviamos junto o papel que faltou.',
    carteirinha: 'Enviamos junto a cópia da carteirinha apresentada no dia.', dados: 'Corrigimos o dado apontado e enviamos a guia outra vez.',
    nao_cobre: 'O serviço está no contrato entre a clínica e este convênio.', pagou_menos: `Faltaram ${reais(g.valor)} para o preço combinado em contrato.`,
  };
  return [`O atendimento de ${diaCheio(g.dia)} foi feito (${g.servico.toLowerCase()}).`, POR[g.motivo] ?? ''].filter(Boolean).join(' ');
}

/** A pergunta de cada grupo de visitas que ninguém cobrou. */
export const pergunta = (s: Solta): string =>
  `${plural(s.n, 'visita', 'visitas')} de ${s.tipo.toLowerCase()}, ${s.convenio ?? `com "${s.texto ?? 'convênio'}" na ficha`}, ${s.n === 1 ? 'acabou' : 'acabaram'} e ninguém cobrou.`;

/** O que falta para o convênio pagar, na ordem do que resolve antes. Vazio é que está tudo certo. */
export function faltas(a: Aviso, hoje: Dia = a.dia): string[] {
  const DIZ = {
    cadastro: `${a.convenio} não está na lista de convênios`,
    carteirinha_vencida: a.validade ? `Carteirinha ${a.validade < hoje ? 'venceu' : 'vence'} em ${diaCheio(a.validade)}` : 'Carteirinha vencida',
    carteirinha: 'Falta o número da carteirinha',
    senha: a.pedida ? 'Senha pedida, ainda sem resposta' : a.venceu ? `A autorização venceu em ${diaCheio(a.venceu)}` : 'Falta a senha',
  };
  return a.falta.map((f) => DIZ[f]);
}
/** "Restam 3 sessões, até 20/01". Diz também quando esta é a última. */
export function sessoes(a: Aviso): string {
  const x = a.autorizacao;
  if (!x) return '';
  const ate = x.vence_em ? `até ${diaCurto(x.vence_em)}` : '';
  if (x.restam === null) return ate ? `Autorizado ${ate}` : 'Autorizado';
  const quantas = a.feita ? `${plural(x.restam, 'sessão depois desta', 'sessões depois desta')}` : x.restam === 1 ? 'Esta é a última sessão autorizada' : `Restam ${x.restam} sessões, contando esta`;
  return [quantas, ate].filter(Boolean).join(', ');
}

/** As partes do dinheiro no período. Uma linha paga a menos está em duas: o que entrou e o que foi negado. */
export type Parte = 'recebido' | 'em_aberto' | 'negado';
export const PARTES: { v: Parte; t: string }[] = [{ v: 'recebido', t: 'Entrou' }, { v: 'em_aberto', t: 'Falta vir' }, { v: 'negado', t: 'Negado' }];
export const naParte = (l: LinhaDele, p: Parte | null): boolean => p === null || (p === 'recebido' ? l.recebido > 0 : p === 'negado' ? l.negado > 0 : l.situacao === 'feito' || l.situacao === 'enviado');
/** O estado de uma linha do extrato em poucas palavras, com o dia que importa. */
export function comoEsta(l: LinhaDele, hoje: Dia): Dito {
  if (l.situacao === 'pago') return { t: l.negado > 0 ? `Pagou ${reais(l.recebido)}` : l.recebido_em ? `Entrou em ${diaCurto(l.recebido_em)}` : 'Entrou', tom: l.negado > 0 ? 'atencao' : '' };
  if (l.situacao === 'negado') return { t: 'Negado', tom: 'critico' };
  if (l.situacao === 'enviado') return l.paga_ate && l.paga_ate < hoje ? { t: `Era até ${diaCurto(l.paga_ate)}`, tom: 'atencao' } : { t: l.paga_ate ? `Pagam até ${diaCurto(l.paga_ate)}` : 'Enviado', tom: '' };
  return { t: 'Por enviar', tom: '' };
}
/** O período numa frase, com o que a pessoa quer saber primeiro: quanto falta vir. */
export function resumo(n: Numeros, quando: string): string {
  if (!n.faturado) return `Nada cobrado ${quando}.`;
  if (!n.em_aberto) return n.negado ? `Nada mais por vir ${quando}. ${reais(n.negado)} foram negados.` : `Tudo que foi feito ${quando} já entrou.`;
  return `Falta vir ${reais(n.em_aberto)} de ${reais(n.faturado)} feitos ${quando}.`;
}
export interface Quem { id: string; nome: string; dias: Dia[]; servicos: string[] }
/** Quem foi atendido por ele e em que dias: quem vem mais, primeiro. Dois serviços na mesma visita são um dia só. */
export function quemVeio(l: LinhaDele[]): Quem[] {
  const m = new Map<string, Quem>();
  for (const x of l) {
    const q = m.get(x.paciente.id) ?? { id: x.paciente.id, nome: x.paciente.nome, dias: [], servicos: [] };
    if (!q.dias.includes(x.dia)) q.dias.push(x.dia);
    if (!q.servicos.includes(x.servico)) q.servicos.push(x.servico);
    m.set(x.paciente.id, q);
  }
  for (const q of m.values()) q.dias.sort();
  return [...m.values()].sort((a, b) => b.dias.length - a.dias.length || a.nome.localeCompare(b.nome, 'pt-BR'));
}
/** Onde um dia cai no período, de 0 a 100. */
export function lugarNo(dia: Dia, de: Dia, ate: Dia): number {
  const t = (d: Dia): number => Date.parse(`${d}T00:00:00Z`);
  return ate > de ? Math.max(0, Math.min(100, (100 * (t(dia) - t(de))) / (t(ate) - t(de)))) : 50;
}
/** O servidor troca a ficha inteira: cada tela manda o que mudou por cima do que já estava. */
export const corpoFicha = (f: Ficha, muda: Partial<Ficha> = {}): Record<string, unknown> => {
  const x = { ...f, ...muda };
  return { versao: f.versao, tambem: x.tambem, contato: x.contato, dia_entrega: x.dia_entrega, enviar_em: x.enviar_em, contestar_em: x.contestar_em, responde_em: x.responde_em, paga_em: x.paga_em, dias_uteis: x.dias_uteis, cai_no_util: x.cai_no_util, contrato_em: x.contrato_em, observacao: x.observacao, registro_ans: x.registro_ans, codigo_na_operadora: x.codigo_na_operadora, tipo_consulta: x.tipo_consulta, retencoes: x.retencoes };
};
/** A visita que ninguém cobrou por causa do nome solto espera: ligar o nome responde as duas perguntas. */
export const semOsSoltos = (s: Solta[], v: AVincular[]): Solta[] => {
  const n = (t: string | null): string => semAcento(t ?? '').trim();
  const textos = new Set(v.map((x) => n(x.texto)));
  return s.filter((x) => x.convenio_id || !textos.has(n(x.texto)));
};
