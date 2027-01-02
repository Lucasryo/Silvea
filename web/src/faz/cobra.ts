import { agenda } from '../agenda/estado.svelte';
import type { Forma, Lancamento } from '../dinheiro/tipos';
import { le, pede } from '../nucleo/api';
import { reais } from '../nucleo/dinheiro';
import { sessao } from '../nucleo/sessao.svelte';
import { hora, partes } from '../nucleo/tempo';
import type { Centavos, Compromisso, Id } from '../nucleo/tipos';
import { contas, type Balcao, type Conta } from '../pix/chave';
import type { Caso } from './caso.svelte';
import { pedindo } from './estado.svelte';
import { diaClaro } from './quando';

type Quem = { id: Id; nome: string };
const diz = (x: Compromisso): string => {
  const h = partes(x.inicio, sessao.fuso);
  return `${agenda.nomeTipo(x.tipo_id)}, ${diaClaro(h.dia, sessao.hoje).toLowerCase()} às ${hora(h.min)}`;
};
const deHoje = (q: Quem): Compromisso[] => agenda.doDia(sessao.hoje).filter((x) => x.paciente.id === q.id && x.situacao !== 'faltou' && x.situacao !== 'cancelado');

/** O horário de hoje diz do que é o dinheiro. Sem ele, recebe pela ficha: a parcela, ou o que ficou para trás. */
export async function doBalcao(c: Caso): Promise<void> {
  const q = c.v<Quem>('quem');
  c.tira('horario');
  c.nao = '';
  if (!q) return;
  // "Pagou a consulta de terça": a visita é a do dia dito. Sem ela, o cartão diz que não usou.
  const dia = c.p.dia && c.p.dia.v !== sessao.hoje ? c.p.dia : null;
  const h = dia ? (await le<{ compromissos: Compromisso[] }>(`/agenda?de=${dia.v}&ate=${dia.v}`)).compromissos.filter((y) => y.paciente.id === q.id && y.situacao !== 'faltou' && y.situacao !== 'cancelado') : deHoje(q);
  if (dia && !h.length) c.p.sobrou ||= dia.trecho;
  const x = h.find((y) => ['atendimento', 'finalizado', 'chegou'].includes(y.situacao)) ?? h[0];
  if (x) {
    c.poe({ k: 'horario', nome: 'Da visita', jeito: 'escolha', v: x.id, t: diz(x), de: dia ? 'da agenda' : 'da agenda de hoje', opcoes: h.length > 1 ? h.map((y) => ({ v: y.id, t: diz(y) })) : undefined });
  }
  if (!c.acha('valor')?.v) {
    const b = await le<Balcao>(`/balcao/${x?.id ?? `paciente/${q.id}`}`).catch(() => null);
    const conta = b && contas(b)[0];
    if (conta) c.poe({ k: 'valor', nome: 'Valor', jeito: 'reais', v: conta.valor, t: reais(conta.valor), de: conta.diz || 'do que falta receber', precisa: true });
  }
  if (!c.acha('valor')) c.poe(quanto());
}
const quanto = () => ({ k: 'valor', nome: 'Valor', jeito: 'reais' as const, v: null, t: '', de: '', precisa: true, pede: 'Quanto?' });

/* ---------- o Pix pela conversa ---------- */
/** O balcão que cada cartão leu: o servidor recusa se alguém mexeu no dinheiro deste horário depois disso. */
const lido = new WeakMap<Caso, Balcao>();
const daConta = (c: Caso): Conta | undefined => {
  const b = lido.get(c), k = c.v<string>('conta'), v = c.v<Centavos>('valor');
  const l = b ? contas(b) : [];
  // Mudou o valor à mão: já não é aquela conta, é outra cobrança do mesmo horário.
  return l.find((x) => x.k === k && x.valor === v) ?? (k ? undefined : l.find((x) => x.valor === v));
};
/** A visita de hoje ou, sem ela, a próxima: dá para cobrar antes de a pessoa vir. */
export async function doPix(c: Caso, frente: Compromisso[], mudou = 'quem'): Promise<void> {
  const q = c.v<Quem>('quem');
  c.nao = '';
  if (!q) return;
  if (mudou === 'quem') {
    const v = deHoje(q);
    const l = (v.length ? v : frente.filter((x) => x.paciente.id === q.id && ['marcado', 'confirmado'].includes(x.situacao))).sort((a, b) => a.inicio.localeCompare(b.inicio)).slice(0, 6);
    const x = l.find((y) => ['atendimento', 'finalizado', 'chegou'].includes(y.situacao)) ?? l[0];
    c.tira('horario');
    c.tira('conta');
    if (!x) return void (c.nao = `${q.nome} não tem horário hoje nem daqui para a frente. Outra cobrança se lança no Caixa.`);
    c.poe({ k: 'horario', nome: 'Da visita', jeito: 'escolha', v: x.id, t: diz(x), de: 'da agenda', opcoes: l.length > 1 ? l.map((y) => ({ v: y.id, t: diz(y) })) : undefined });
  }
  if (mudou === 'conta') {
    const x = contas(lido.get(c)!).find((y) => y.k === c.v('conta'));
    if (x) c.poe({ ...quanto(), v: x.valor, t: reais(x.valor), de: x.diz || 'do que falta receber' });
    return;
  }
  const b = await le<Balcao>(`/balcao/${c.v<Id>('horario')!}`);
  lido.set(c, b);
  if (!b.tem_pix) return void (c.nao = `A clínica ainda não disse a chave Pix dela. ${sessao.pode('ConfigurarFaturamento') ? 'Você cadastra em Dados da clínica.' : 'A gerência cadastra em Dados da clínica.'}`);
  const { valor } = c.p;
  const l = contas(b), x = l[0], paga = !l.length && b.recebidas.some((y) => y.daqui);
  // Visita paga não impede cobrar mais, mas quem pede fica sabendo antes de nascer outra conta.
  if (valor) return void c.poe({ ...quanto(), v: valor.v, t: reais(valor.v), de: 'da sua frase', trecho: valor.trecho, confere: paga ? 'Esta visita já está paga. Gerar cria outra cobrança, a mais.' : valor.palpite ? 'Entendi assim. Confira.' : undefined });
  c.tira('conta');
  if (x && l.length > 1) c.poe({ k: 'conta', nome: 'O que', jeito: 'escolha', v: x.k, t: x.nome, de: x.diz || 'do que falta receber', opcoes: l.map((y) => ({ v: y.k, t: y.nome, sub: [reais(y.valor), y.diz].filter(Boolean).join(', ') })) });
  c.poe(x ? { ...quanto(), v: x.valor, t: reais(x.valor), de: x.diz || 'do que falta receber' } : { ...quanto(), pede: b.convenio ? `É pelo ${b.convenio}. Quanto cobrar à parte?` : paga ? 'Esta visita já está paga. Quanto cobrar a mais?' : 'Quanto?' });
}
/** Gerar cria a conta a receber, ou usa a que já existe. O dinheiro só entra quando alguém, ou o banco da clínica, confirma. */
export async function gera(c: Caso): Promise<boolean> {
  const b = lido.get(c)!, x = daConta(c);
  if (x?.aberta) c.conta = x.aberta.id;
  else {
    const vistos = [...b.abertas, ...b.recebidas].filter((l) => l.daqui).length;
    const l = await pede<Lancamento>('POST', `/balcao/${c.v<Id>('horario')!}`, { id: c.id('pix', c.v('horario'), c.v('valor'), x?.k), valor: c.v<Centavos>('valor')!, vistos, ...(x?.feitos && { feitos: x.feitos, descricao: x.nome.slice(0, 200) }) }, { repete: true });
    c.conta = l.id;
  }
  return true;
}
export async function leva(c: Caso): Promise<void> {
  const h = c.v<Id>('horario')!;
  pedindo.receber = { compromisso: h, caminho: h, b: await le<Balcao>(`/balcao/${h}`), valor: c.v<Centavos>('valor'), forma: 'pix' satisfies Forma };
  pedindo.preenche('Mostre o QR, e confirme quando o Pix cair.');
}
