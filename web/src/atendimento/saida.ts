import { ErroApi, le, pede } from '../nucleo/api';
import { assinaLote } from '../painel/lote';
import { alta } from '../nucleo/tempo';
import type { Atendimento, AvisoReceita, Documento, Id, Receita } from '../nucleo/tipos';
import { folhasProntas } from '../receita/folhas';
import { comForma, fraseDe, limpo, mesmaFrase, type Agora } from '../receita/frase';
import type { Solto } from '../receita/doTexto.svelte';
import { doisNoNome, outroDentro } from '../receita/outro';
import { prontos } from '../receita/separa';
import { chave } from '../documentos/nome';
import { papeisDeHoje } from './documento';

/** O que foi começado nesta consulta e pode sair no mesmo PIN que a encerra. */
export interface Papel {
  tipo: 'receita' | 'documento';
  id: Id;
  /** A versão que apareceu na lista. Mudou depois, o servidor recusa. */
  versao: number;
  titulo: string;
  /** O que vai no papel, linha por linha: quem assina lê aqui mesmo. */
  linhas: string[];
  /** O pedaço da consulta de onde cada linha veio, quando o papel não diz o mesmo. */
  difere?: string[];
  /** O que ainda prende este papel. Com alergia ou dado faltando, ele só se assina na folha dele. */
  prende: string;
  avisos: Pick<AvisoReceita, 'id' | 'texto' | 'tipo' | 'geral'>[];
  /** O que a Silvea não conhece e pode ter deixado passar. */
  fora: string[];
  /** Leva o CID, que revela a doença: só sai com a autorização da pessoa, perguntada na lista. */
  cid?: boolean;
}
export function daReceita(r: Receita): Papel {
  const prende = r.itens.map((i, n) => {
    const o = r.cuidado ? null : outroDentro({ nome: i.nome, instrucao: fraseDe(i) });
    const d = r.cuidado || i.medicamento_id ? null : doisNoNome(i.nome);
    const falta = r.cuidado ? (i.instrucao.trim() ? '' : 'falta dizer como fazer') : r.faltas?.find((x) => x.item === n)?.texto;
    return d ? `Há dois remédios no nome de um item: ${d.um} e ${d.outro}` : o ? `${alta(o.nome)} está no jeito de tomar de ${i.nome}` : falta ? `${i.nome}: ${falta}` : '';
  }).find(Boolean);
  return {
    tipo: 'receita', id: r.id, versao: r.versao, titulo: r.cuidado ? 'Prescrição' : 'Receita',
    linhas: r.itens.map((i) => [comForma(i), fraseDe(i)].filter(Boolean).join(', ')),
    difere: r.itens.map((i, n) => (r.diferem?.includes(n) ? (i.trecho ?? '') : '')),
    // Dose ou ritmo improvável se confirma na folha, digitando o número de novo, com a frase ao lado.
    prende: prende ?? r.avisos.find((a) => a.trava)?.texto ?? (r.avisos.some((a) => a.id.startsWith('dose:')) ? 'Confira a dose na folha da receita' : ''),
    avisos: r.avisos.filter((a) => !a.trava),
    fora: (r.desconhecidos ?? []).filter((n) => !r.avisos.some((a) => a.item === n && a.tipo === 'alergia')).flatMap((n) => r.itens[n]?.nome ?? []),
  };
}
/** A lacuna com o nome como está no modelo: no banco ela mora sem acento. */
const nomeDa = (base: string, k: string): string => [...base.matchAll(/\[([^\]]+)\]/g)].map((m) => m[1]!).find((n) => chave(n) === k) ?? k;
export const doDocumento = (d: Documento): Papel => ({
  tipo: 'documento', id: d.id, versao: d.versao, titulo: d.titulo,
  linhas: Object.entries(d.campos).filter(([, v]) => v.trim()).map(([k, v]) => `${alta(nomeDa(d.base, k))}: ${v}`),
  prende: d.faltam.length ? `Falta preencher ${d.faltam.join(', ')}` : '',
  avisos: [], fora: [], ...(/\bcid(?:-?1[01])?\b/i.test(d.texto) && { cid: true }),
});

export async function papeisDaConsulta(a: Pick<Atendimento, 'id' | 'paciente' | 'receitas' | 'profissional'>): Promise<Papel[]> {
  await prontos().catch(() => {});
  const r = Promise.all(a.receitas.filter((x) => x.situacao === 'rascunho' && x.itens.length).map((x) => le<Receita>(`/receitas/${x.id}`)));
  const d = papeisDeHoje(a.paciente.id).then((l) => Promise.all(l.filter((x) => x.situacao === 'rascunho' && (x.assina === 'profissional' || x.assina === 'os_dois')).map((x) => le<Documento>(`/documentos/${x.id}`))));
  const [receitas, documentos] = await Promise.all([r, d]);
  return [
    ...receitas.filter((x) => x.situacao === 'rascunho' && x.itens.length).map(daReceita),
    ...documentos.filter((x) => x.atendimento_id === a.id && x.situacao === 'rascunho' && x.profissional?.id === a.profissional.id).map(doDocumento),
  ];
}

/**
 * O texto mudou depois que o remédio foi para a receita, e a pessoa disse qual vale. `texto`: entra o item de agora, ou sai
 * o que ele não manda mais tomar. `receita`: fica o que está, preso à frase de agora.
 */
export async function resolveSolto(s: Solto, agora: Agora | null, vale: 'texto' | 'receita'): Promise<void> {
  const r = await le<Receita>(`/receitas/${s.receita}`);
  const novo = vale === 'texto' && agora ? await (await import('../receita/cria')).itemDito({ ...agora, nome: alta(agora.nome) }) : null;
  const itens = r.itens.flatMap((i, n) => {
    if (n !== s.item || i.nome !== s.nome) return [limpo(i)];
    if (vale === 'texto') return novo ? [novo] : [];
    const { trecho: _t, ...x } = limpo(i);
    return [agora ? { ...x, trecho: agora.trecho } : x];
  });
  if (itens.length) await pede('PUT', `/receitas/${r.id}`, { versao: r.versao, itens });
  else await pede('DELETE', `/receitas/${r.id}`, undefined, { repete: true });
}
/** Os que só mudaram em volta se prendem sozinhos. Os outros, a pessoa escolhe. */
export const soEmVolta = (s: Solto, agora: Agora | null): boolean => Boolean(s.situacao === 'rascunho' && agora && mesmaFrase({ nome: s.nome, instrucao: s.era, jeito: 'texto' }, agora));

const JA_FOI = ['assinada', 'emitido'];
/**
 * O mesmo PIN em cada papel. Com o módulo, vai tudo num pedido; sem ele, um por um, na rota de cada um. Devolve o recado
 * de cada papel que não saiu. PIN errado para no primeiro.
 */
export async function assina(pin: string, l: Papel[], lote: boolean): Promise<Record<Id, string>> {
  const nao: Record<Id, string> = {};
  const cientes = (p: Papel): { id: string }[] => p.avisos.map((a) => ({ id: a.id }));
  if (lote) {
    const r = await assinaLote(pin, l.map((p) => ({ tipo: p.tipo, id: p.id, versao: p.versao, cientes: cientes(p), ...(p.cid && { cid_autorizado: true }) })));
    for (const x of r.itens) if (!x.assinado) nao[x.id] = x.erro?.mensagem ?? 'Não saiu agora. Tente de novo.';
    return nao;
  }
  for (const p of l) {
    try {
      if (p.tipo === 'receita') await pede('POST', `/receitas/${p.id}/assinar`, { versao: p.versao, pin, cientes: cientes(p) }, { repete: true });
      else await pede('POST', `/documentos/${p.id}/emitir`, { versao: p.versao, pin, ...(p.cid && { cid_autorizado: true }) }, { repete: true });
    } catch (e) {
      if (!(e instanceof ErroApi) || e.status === 0 || e.status === 401 || e.status === 429 || e.codigo.includes('pin')) throw e;
      if (!JA_FOI.includes(e.codigo)) nao[p.id] = e.message;
    }
  }
  return nao;
}

/** Tudo o que esta consulta já tem assinado, folha por folha, para ver e imprimir de uma vez. */
export async function folhasDaConsulta(a: Pick<Atendimento, 'id' | 'paciente' | 'receitas'>): Promise<{ nome: string; caminho: string }[]> {
  const [receitas, papeis] = await Promise.all([
    Promise.all(a.receitas.filter((x) => x.situacao === 'assinada').map((x) => le<Receita>(`/receitas/${x.id}`))),
    papeisDeHoje(a.paciente.id).then((l) => Promise.all(l.filter((x) => x.situacao !== 'rascunho' && x.situacao !== 'cancelado').map((x) => le<Documento>(`/documentos/${x.id}`)))),
  ]);
  return [...receitas.flatMap(folhasProntas), ...papeis.filter((d) => d.atendimento_id === a.id).map((d) => ({ nome: d.titulo, caminho: `/documentos/${d.id}/papel` }))];
}
