import { agenda } from '../agenda/estado.svelte';
import { le } from '../nucleo/api';
import { reais } from '../nucleo/dinheiro';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { anos, diaCheio, diaFalado, horaDe, idade, partes } from '../nucleo/tempo';
import { plural, primeiro } from '../nucleo/texto';
import type { Alergia, Id, Instante, Paciente, Perguntada } from '../nucleo/tipos';
import type { DePessoa } from './dito';
import { achou, deQuem, quemE, type DeQuem } from './quem';
import type { Linha, Resposta } from './responde';

interface Movimento { tipo: 'horario' | 'dinheiro' | 'mensagem'; id: Id; quando: Instante; titulo: string; situacao: string; por: string | null }
interface Deve { itens: { paciente_id: Id; soma: number; dias: number; contas: unknown[] }[] }
interface NaLinha { itens: { tipo: string; quando: Instante; profissional?: string | null }[] }

/** O que o cargo de quem pergunta já vê em outra tela, junto numa resposta só. O que ele não vê nem é pedido. */
export async function responde(d: DePessoa, de: DeQuem | null): Promise<Resposta> {
  const p = await quemE(d.quem, de);
  if (!p) return deQuem();
  if (!achou(p)) return p;
  const quer = (...v: DePessoa['quer'][]): boolean => d.quer === 'tudo' || v.includes(d.quer);
  const dinheiro = sessao.pode('VerFinanceiro'), pront = sessao.pode('VerProntuario');
  const eu = primeiro(p.nome), base = { mais: 0, clinica: true, quem: p, fonte: `a ficha de ${eu}`, abre: () => rota.vai(`/pacientes/${p.id}`) };
  if (d.quer === 'deve' && !dinheiro) return { ...base, frase: 'O seu acesso não mostra o dinheiro.', sub: 'A gerência pode mudar em Quem pode o quê.', linhas: [] };
  if (d.quer === 'alergia' && !pront) return { ...base, frase: 'O seu acesso não mostra alergias.', sub: 'A gerência pode mudar em Quem pode o quê.', linhas: [] };
  const nada = Promise.resolve(null);
  const [f, mov, linha, al, dev] = await Promise.all([
    le<Paciente>(`/pacientes/${p.id}`),
    quer('veio') ? le<{ itens: Movimento[] }>(`/pacientes/${p.id}/movimentos`) : nada,
    // Para quem lê prontuário, o horário que virou atendimento está na linha, e não nos movimentos.
    quer('veio') && pront ? le<NaLinha>(`/pacientes/${p.id}/linha`) : nada,
    quer('alergia') && pront ? le<{ itens: Alergia[]; perguntada: Perguntada | null }>(`/pacientes/${p.id}/alergias`) : nada,
    quer('deve') && dinheiro ? le<Deve>('/devedores') : nada,
  ]);
  const dia = (i: Instante): string => diaFalado(partes(i, sessao.fuso).dia, sessao.hoje);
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
  const semAlergia = al?.perguntada ? `sem alergia, perguntado em ${diaCheio(partes(al.perguntada.em, sessao.fuso).dia)}` : 'ninguém perguntou ainda';
  if (d.quer === 'deve') return { ...base, frase: deve ? `${eu} deve ${reais(deve.soma)}.` : `${eu} não tem conta vencida.`, sub: deve ? `${plural(deve.contas.length, 'conta', 'contas')}, a mais antiga vencida há ${plural(deve.dias, 'dia', 'dias')}.` : 'Conta de convênio não entra aqui.', linhas: [] };
  if (d.quer === 'alergia') return { ...base, cuidado: Boolean(alergias), frase: alergias ? `${eu} tem alergia a ${alergias}.` : al?.perguntada ? `${eu} não tem alergia registrada.` : `Ninguém perguntou de alergia a ${eu} ainda.`, sub: al?.perguntada && !alergias ? `Perguntado por ${al.perguntada.por} em ${diaCheio(partes(al.perguntada.em, sessao.fuso).dia)}.` : '', linhas: [] };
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
  return { ...base, frase: prox ? `${eu} vem ${volta}.` : `${eu} não tem horário marcado.`, sub: [f.nascimento && anos(idade(f.nascimento, sessao.hoje)), dinheiro && !deve && 'nada vencido'].filter(Boolean).join(', '), linhas: linhas.filter((x): x is Linha => Boolean(x)) };
}
