import { ErroApi, le, pede } from '../nucleo/api';
import { alta } from '../nucleo/tempo';
import type { Atendimento, AvisoReceita, Documento, Id, Receita } from '../nucleo/tipos';
import { comoTomar, faltaDe, folhasProntas } from '../receita/leitura';
import { doisNoNome, outroDentro, prontos } from '../receita/separa';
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
  /** O que ainda prende este papel. Com alergia ou dado faltando, ele só se assina na folha dele. */
  prende: string;
  avisos: Pick<AvisoReceita, 'id' | 'texto' | 'tipo' | 'geral'>[];
  /** O que a Silvea não conhece e pode ter deixado passar. */
  fora: string[];
}
export function daReceita(r: Receita): Papel {
  const prende = r.itens.map((i, n) => {
    const o = r.cuidado ? null : outroDentro({ nome: i.nome, instrucao: comoTomar(i) });
    const d = r.cuidado || i.medicamento_id ? null : doisNoNome(i.nome);
    const falta = r.cuidado ? (i.instrucao.trim() ? '' : 'dizer como fazer') : faltaDe({ ...i, falta_tipo: Boolean(r.falta_tipo?.includes(n)) });
    return d ? `Há dois remédios no nome de um item: ${d.um} e ${d.outro}` : o ? `${alta(o.nome)} está no jeito de tomar de ${i.nome}` : falta ? `${i.nome}: falta ${falta}` : '';
  }).find(Boolean);
  return {
    tipo: 'receita', id: r.id, versao: r.versao, titulo: r.cuidado ? 'Prescrição' : 'Receita',
    linhas: r.itens.map((i) => [i.nome, comoTomar(i)].filter(Boolean).join(', ')),
    // Dose ou ritmo improvável se confirma na folha, digitando o número de novo, com a frase ao lado.
    prende: prende ?? r.avisos.find((a) => a.trava)?.texto ?? (r.avisos.some((a) => a.id.startsWith('dose:')) ? 'Confira a dose na folha da receita' : ''),
    avisos: r.avisos.filter((a) => !a.trava),
    fora: r.cuidado ? [] : r.itens.filter((i) => !i.medicamento_id).map((i) => i.nome),
  };
}
export const doDocumento = (d: Documento): Papel => ({
  tipo: 'documento', id: d.id, versao: d.versao, titulo: d.titulo,
  linhas: Object.entries(d.campos).filter(([, v]) => v.trim()).map(([k, v]) => `${k[0]!.toUpperCase()}${k.slice(1)}: ${v}`),
  prende: d.faltam.length ? `Falta preencher ${d.faltam.join(', ')}` : /\bCID\b/i.test(d.texto) ? 'Leva o CID. A folha pergunta se a pessoa autoriza' : '',
  avisos: [], fora: [],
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

interface Saiu { id: Id; assinado: boolean; erro?: { codigo: string; mensagem: string } }
const JA_FOI = ['assinada', 'emitido'];
/**
 * O mesmo PIN em cada papel. Com o módulo, vai tudo num pedido; sem ele, um por um, na rota de cada um. Devolve o recado
 * de cada papel que não saiu. PIN errado para no primeiro.
 */
export async function assina(pin: string, l: Papel[], lote: boolean): Promise<Record<Id, string>> {
  const nao: Record<Id, string> = {};
  const cientes = (p: Papel): { id: string }[] => p.avisos.map((a) => ({ id: a.id }));
  if (lote) {
    const r = await pede<{ itens: Saiu[] }>('POST', '/assinar-lote', { pin, itens: l.map((p) => ({ tipo: p.tipo, id: p.id, versao: p.versao, cientes: cientes(p) })) }, { repete: true });
    for (const x of r.itens) if (!x.assinado && !JA_FOI.includes(x.erro?.codigo ?? '')) nao[x.id] = x.erro?.mensagem ?? 'Não saiu agora. Tente de novo.';
    return nao;
  }
  for (const p of l) {
    try {
      if (p.tipo === 'receita') await pede('POST', `/receitas/${p.id}/assinar`, { versao: p.versao, pin, cientes: cientes(p) }, { repete: true });
      else await pede('POST', `/documentos/${p.id}/emitir`, { versao: p.versao, pin }, { repete: true });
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
