import { agenda } from '../agenda/estado.svelte';
import { estaEscrita, registraAlergia, semAlergia as semAlergiaNaFicha } from '../atendimento/alergia';
import { le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { reais } from '../nucleo/dinheiro';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { alta, diaCheio, diaCurto, diaDaSemana, diaFalado, horaDe, idadeDe, partes, SEMANA, somaDias } from '../nucleo/tempo';
import { lista, plural, primeiro, semAcento } from '../nucleo/texto';
import type { Exame } from '../pacientes/exames';
import type { DoAno } from '../recibos/tipos';
import type { Alergia, AlergiasDele, Compromisso, Dia, Id, Instante, Paciente } from '../nucleo/tipos';
import { contas, type Balcao } from '../pix/chave';
import type { DePessoa } from './dito';
import { telefone } from '../pacientes/diz';
import { achou, deQuem, quemE, type DeQuem } from './quem';
import type { Linha, Resposta } from './responde';

interface Movimento { tipo: 'horario' | 'dinheiro' | 'mensagem'; id: Id; quando: Instante; titulo: string; situacao: string; por: string | null }
interface Deve { itens: { paciente_id: Id; soma: number; dias: number; contas: unknown[] }[] }
interface NaLinha { itens: { tipo: string; quando: Instante; profissional?: string | null }[] }

/** A pessoa contou uma alergia: nada se registra sem o toque, e a resposta diz isso antes de qualquer outra coisa. */
async function anota(p: { id: Id; nome: string }, ditas: string[], base: Pick<Resposta, 'mais' | 'clinica' | 'quem' | 'fonte' | 'abre'>): Promise<Resposta> {
  const eu = primeiro(p.nome), diz = lista(ditas);
  if (!registraAlergia()) return { ...base, frase: 'Não registrei a alergia.', sub: 'O seu acesso não registra. Avise quem atende ou a enfermagem.', linhas: [] };
  const { itens } = await le<{ itens: Alergia[] }>(`/pacientes/${p.id}/alergias`);
  const faltam = ditas.filter((s) => !itens.some((x) => semAcento(x.substancia) === s));
  if (!faltam.length) return { ...base, cuidado: true, frase: `A alergia a ${diz} já está na ficha de ${eu}.`, sub: '', linhas: [] };
  // O número nasce com a resposta: dois toques guardam uma alergia só.
  const registra = (s: string, id = uuid7()) => (): void => void pede('POST', `/pacientes/${p.id}/alergias`, { id, substancia: alta(s), reacao: null, gravidade: 'desconhecida' }, { repete: true }).then(() => avisos.mostra(`Alergia a ${s} registrada na ficha de ${eu}`), (e: unknown) => avisos.ruim(recado(e)));
  return { ...base, cuidado: true, frase: 'Ainda não registrei a alergia.', sub: `Confira se é de ${p.nome}, e toque para guardar. A receita só avisa do que está na ficha.`, linhas: faltam.map((s) => ({ id: s, nome: `Registrar ${s} na ficha`, sub: `de ${p.nome}`, vai: registra(s) })) };
}
/** O dia com o nome e a data, para ninguém fazer conta. */
const diaDito = (i: Instante): string => {
  const d = partes(i, sessao.fuso).dia, f = diaFalado(d, sessao.hoje), perto = /^(?:hoje|amanhã|ontem)$/.test(f);
  const longe = Math.abs(Date.parse(d) - Date.parse(sessao.hoje)) > 92 * 86_400_000;
  return `${perto ? `${f}, ` : ''}${SEMANA[diaDaSemana(d)]}, ${longe ? diaCheio(d) : diaCurto(d)}`;
};
type Base = Pick<Resposta, 'mais' | 'clinica' | 'quem' | 'fonte' | 'abre'>;
/** "Já chegou?", "confirmou?": o que a agenda diz do horário de hoje ou, sem ele, do próximo. */
async function daVisita(p: { id: Id; nome: string }, quer: 'hoje' | 'confirmou' | 'pagou', base: Base): Promise<Resposta> {
  const eu = primeiro(p.nome), diz = (frase: string, sub = ''): Resposta => ({ ...base, frase, sub, linhas: [] });
  if (!sessao.pode('VerAgenda')) return diz('O seu acesso não mostra a agenda.', 'A gerência pode mudar em Quem pode o quê.');
  const ate = quer === 'confirmou' ? somaDias(sessao.hoje, 41) : sessao.hoje;
  const { compromissos } = await le<{ compromissos: Compromisso[] }>(`/agenda?de=${sessao.hoje}&ate=${ate}`);
  const v = compromissos.filter((c) => c.paciente.id === p.id && c.situacao !== 'cancelado').sort((a, b) => a.inicio.localeCompare(b.inicio));
  const c = v.find((x) => ['marcado', 'confirmado'].includes(x.situacao)) ?? v.at(-1);
  if (quer === 'pagou') {
    if (!sessao.pode('ReceberNoBalcao') && !sessao.pode('VerFinanceiro')) return diz('O seu acesso não mostra o dinheiro.', 'A gerência pode mudar em Quem pode o quê.');
    const b = await le<Balcao>(`/balcao/${c?.id ?? `paciente/${p.id}`}`), falta = contas(b), ja = b.recebidas.filter((x) => x.daqui);
    const visita = c ? `de ${diaDito(c.inicio)}` : '';
    if (falta.length) return diz(`${eu} ainda não pagou: falta ${reais(falta.reduce((s, x) => s + x.valor, 0))}.`, falta.map((x) => [x.nome, x.diz].filter(Boolean).join(', ')).join('; '));
    return ja.length ? diz(`${eu} pagou a visita ${visita}.`, ja.map((x) => reais(x.valor)).join(', ')) : diz(b.convenio && c ? `A visita ${visita} é pelo ${b.convenio}.` : `${eu} não tem nada a pagar${c ? ` na visita ${visita}` : ''}.`);
  }
  if (!c) return diz(`${eu} não tem horário ${quer === 'hoje' ? `hoje, ${diaCurto(sessao.hoje)}` : 'marcado daqui para a frente'}.`);
  const onde = `${diaDito(c.inicio)}, às ${horaDe(c.inicio, sessao.fuso)}`, as = c.chegou_em ? ` às ${horaDe(c.chegou_em, sessao.fuso)}` : '';
  if (quer === 'confirmou') return diz(c.situacao === 'marcado' ? `${eu} ainda não confirmou.` : c.situacao === 'confirmado' ? `${eu} confirmou.` : c.situacao === 'faltou' ? `${eu} está com falta.` : `${eu} já veio.`, `O horário é ${onde}.`);
  const como = { marcado: 'ainda não chegou', confirmado: 'confirmou, e ainda não chegou', chegou: `chegou${as}`, atendimento: 'está em atendimento', finalizado: 'já passou pelo atendimento', faltou: 'está com falta', cancelado: '' }[c.situacao];
  return diz(`${eu} ${como}.`, `O horário é ${onde}.`);
}
interface Periodo { de: Dia; ate: Dia; diz: string; /** A pessoa disse de quando. */ dito: boolean }
/** Quanto a pessoa pagou no período, e o recibo de cada pagamento: os dois saem da mesma lista da ficha. */
async function doDinheiro(p: { id: Id; nome: string }, d: DePessoa, base: Base, q?: Periodo): Promise<Resposta> {
  const eu = primeiro(p.nome);
  if (!['ReceberNoBalcao', 'EditarFinanceiro', 'VerFinanceiro'].some((x) => sessao.pode(x as Parameters<typeof sessao.pode>[0]))) return { ...base, frase: 'O seu acesso não mostra o dinheiro.', sub: 'A gerência pode mudar em Quem pode o quê.', linhas: [] };
  const ano = (q?.dito && d.quanto ? q.de : sessao.hoje).slice(0, 4), noAno = { de: `${ano}-01-01`, ate: `${ano}-12-31`, diz: `em ${ano}` };
  const { de, ate, diz } = q?.dito && d.quanto && q.ate.startsWith(ano) ? q : noAno;
  const v = (await le<DoAno>(`/pacientes/${p.id}/pagamentos?ano=${ano}`)).itens.filter((x) => x.dia >= de && x.dia <= ate).sort((a, b) => b.dia.localeCompare(a.dia));
  const abre = (): void => rota.vai(`/pacientes/${p.id}?aba=dinheiro`), soma = v.reduce((s, x) => s + x.valor, 0);
  const linhas = v.slice(0, 5).map((x) => ({ id: x.lancamento_id, nome: x.descricao, sub: [diaCheio(x.dia), x.recibo && `recibo ${x.recibo}`].filter(Boolean).join(', '), valor: reais(x.valor), vai: abre }));
  const mais = Math.max(0, v.length - 5);
  if (d.quer === 'recibo') return { ...base, abre, linhas, mais, frase: v.length ? `O recibo de ${eu} sai na ficha, em Dinheiro.` : `${eu} não pagou nada ${diz}.`, sub: v.length ? 'Toque no pagamento, e lá se dá ou se imprime o recibo.' : 'O recibo sai de um pagamento que entrou.' };
  return { ...base, abre, linhas, mais, frase: v.length ? `${eu} pagou ${reais(soma)} ${diz}.` : `${eu} não pagou nada ${diz}.`, sub: v.length > 1 ? `Em ${v.length} pagamentos.` : '' };
}
/** O que o cargo de quem pergunta já vê em outra tela, junto numa resposta só. O que ele não vê nem é pedido. */
export async function responde(d: DePessoa, de: DeQuem | null, quando?: Periodo): Promise<Resposta> {
  const p = await quemE(d.quem, de);
  if (!p) return deQuem();
  if (!achou(p)) return p;
  const quer = (...v: DePessoa['quer'][]): boolean => d.quer === 'tudo' || v.includes(d.quer);
  const dinheiro = sessao.pode('VerFinanceiro'), pront = sessao.pode('VerProntuario');
  const eu = primeiro(p.nome), base = { mais: 0, clinica: true, quem: p, fonte: `a ficha de ${eu}`, abre: () => rota.vai(`/pacientes/${p.id}`) };
  if (d.quer === 'deve' && !dinheiro) return { ...base, frase: 'O seu acesso não mostra o dinheiro.', sub: 'A gerência pode mudar em Quem pode o quê.', linhas: [] };
  if (d.quer === 'anota') return anota(p, d.alergias ?? [], base);
  if (d.quer === 'alergia' && !pront) return { ...base, frase: 'O seu acesso não mostra alergias.', sub: 'A gerência pode mudar em Quem pode o quê.', linhas: [] };
  if (d.quer === 'recibo' || d.quanto) return doDinheiro(p, d, base, quando);
  if (d.quer === 'exames') {
    if (!pront) return { ...base, frase: 'O seu acesso não mostra exames.', sub: 'A gerência pode mudar em Quem pode o quê.', linhas: [] };
    const v = (await le<{ itens: Exame[] }>(`/pacientes/${p.id}/exames`)).itens.filter((x) => !x.retirado_em).sort((a, b) => b.feito_em.localeCompare(a.feito_em));
    const abre = (): void => rota.vai(`/pacientes/${p.id}?aba=exames`);
    return { ...base, abre, frase: v.length ? `${plural(v.length, 'exame', 'exames')} na ficha de ${eu}. O último é de ${diaCheio(v[0]!.feito_em)}.` : `Nenhum exame registrado na ficha de ${eu}.`, sub: v.length ? '' : 'Arquivo enviado e ainda não lido fica na ficha, em Exames.', linhas: v.slice(0, 5).map((x) => ({ id: x.id, nome: x.nome, sub: [diaCheio(x.feito_em), x.laboratorio].filter(Boolean).join(', '), vai: abre })), mais: Math.max(0, v.length - 5) };
  }
  if (d.quer === 'hoje' || d.quer === 'confirmou' || d.quer === 'pagou') return daVisita(p, d.quer, base);
  const nada = Promise.resolve(null);
  const [f, mov, linha, al, dev] = await Promise.all([
    le<Paciente>(`/pacientes/${p.id}`),
    quer('veio') ? le<{ itens: Movimento[] }>(`/pacientes/${p.id}/movimentos`) : nada,
    // Para quem lê prontuário, o horário que virou atendimento está na linha, e não nos movimentos.
    quer('veio') && pront ? le<NaLinha>(`/pacientes/${p.id}/linha`) : nada,
    quer('alergia') && pront ? le<AlergiasDele>(`/pacientes/${p.id}/alergias`) : nada,
    quer('deve') && dinheiro ? le<Deve>(`/devedores?paciente=${p.id}`) : nada,
  ]);
  const dia = diaDito;
  const prox = f.proximo;
  const com = prox ? agenda.prof(prox.profissional_id)?.nome : undefined;
  const volta = prox ? `${dia(prox.inicio)} às ${horaDe(prox.inicio, sessao.fuso)}${com ? `, com ${com}` : ''}` : '';
  const vez = [
    ...(mov?.itens ?? []).filter((x) => x.tipo === 'horario' && x.situacao === 'finalizado').map((x) => ({ quando: x.quando, por: x.por })),
    ...(linha?.itens ?? []).filter((x) => x.tipo === 'atendimento').map((x) => ({ quando: x.quando, por: x.profissional ?? null })),
  ].sort((a, b) => b.quando.localeCompare(a.quando))[0];
  const veio = vez ? `${dia(vez.quando)}${vez.por ? `, com ${vez.por}` : ''}` : '';
  const deve = dev?.itens.find((x) => x.paciente_id === p.id);
  const alergias = al?.itens.map((x) => x.substancia).join(', ') ?? '';
  const semAlergia = al?.perguntada ? `sem alergia, perguntado em ${diaCheio(partes(al.perguntada.em, sessao.fuso).dia)}` : al?.escritas?.length ? `${al.escritas.map(estaEscrita).join('. ')}, e a ficha não tem` : al ? semAlergiaNaFicha(null, false, al.negada_no_texto).toLowerCase() : '';
  if (d.quer === 'deve') return { ...base, frase: deve ? `${eu} deve ${reais(deve.soma)}.` : `${eu} não tem conta vencida.`, sub: deve ? `${plural(deve.contas.length, 'conta', 'contas')}, a mais antiga vencida há ${plural(deve.dias, 'dia', 'dias')}.` : 'Conta de convênio não entra aqui.', linhas: [] };
  if (d.quer === 'alergia') return { ...base, cuidado: Boolean(alergias || al?.escritas?.length), frase: alergias ? `${eu} tem alergia a ${alergias}.` : al?.escritas?.length ? `${estaEscrita(al.escritas[0]!)}, e a ficha de ${eu} não tem. Confira.` : al?.perguntada ? `${eu} nega alergia.` : al?.negada_no_texto ? `${semAlergiaNaFicha(null, false, al.negada_no_texto)}. Falta guardar na ficha.` : `Ninguém perguntou de alergia a ${eu} ainda.`, sub: al?.perguntada && !alergias ? `Perguntado por ${al.perguntada.por} em ${diaCheio(partes(al.perguntada.em, sessao.fuso).dia)}.` : '', linhas: [] };
  if (d.quer === 'telefone') return { ...base, frase: f.telefone ? `O telefone de ${eu} é ${telefone(f.telefone)}.` : `${eu} está sem telefone na ficha.`, sub: '', linhas: [] };
  if (d.quer === 'convenio') return { ...base, frase: f.convenio ? `${eu} é do ${f.convenio}.` : `${eu} não tem convênio na ficha.`, sub: f.convenio && f.convenio_validade && f.convenio_validade < sessao.hoje ? `A carteira venceu em ${diaCheio(f.convenio_validade)}.` : '', linhas: [] };
  if (d.quer === 'volta') return { ...base, frase: prox ? `${eu} vem ${volta}.` : `${eu} não tem horário marcado.`, sub: '', linhas: [] };
  if (d.quer === 'veio') return { ...base, frase: veio ? `${eu} veio ${veio}.` : `Não achei nenhuma vinda de ${eu}.`, sub: prox ? `Volta ${volta}.` : 'Sem horário marcado.', linhas: [] };
  const tem = sessao.sistema.alergia || alergias;
  const linhas: (Linha | false | null | undefined | '')[] = [
    al && tem && { id: 'al', nome: 'Alergia', sub: alergias || semAlergia },
    veio && { id: 've', nome: 'Última vinda', sub: veio },
    deve && { id: 'de', nome: 'Conta vencida', sub: `há ${plural(deve.dias, 'dia', 'dias')}`, valor: reais(deve.soma) },
    f.convenio && { id: 'co', nome: 'Convênio', sub: `${f.convenio}${f.convenio_validade && f.convenio_validade < sessao.hoje ? ', carteira vencida' : ''}` },
    f.telefone && { id: 'te', nome: 'Telefone', sub: f.telefone },
  ];
  return { ...base, frase: prox ? `${eu} vem ${volta}.` : `${eu} não tem horário marcado.`, sub: [f.nascimento && idadeDe(f, sessao.hoje), dinheiro && !deve && 'nada vencido'].filter(Boolean).join(', '), linhas: linhas.filter((x): x is Linha => Boolean(x)) };
}
