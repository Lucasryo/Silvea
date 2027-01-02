import { chave, clinico } from '../documentos/nome';
import { busca, le, pede } from '../nucleo/api';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import type { Documento, DocumentoCurto, Id, Lista, ModeloDocumento } from '../nucleo/tipos';
import type { Achado, TipoAchado } from './evolucao';

/** O que a frase da consulta já responde no papel. O resto a pessoa completa na folha. */
const DO_TEXTO: Partial<Record<TipoAchado, { tipo: ModeloDocumento['tipo']; campo: string; valor: (x: Achado) => string }>> = {
  atestado: { tipo: 'atestado', campo: 'dias de afastamento', valor: (x) => `${x.dias} ${x.dias === 1 ? 'dia' : 'dias'}` },
  exame: { tipo: 'exame', campo: 'exames', valor: (x) => x.texto },
  encaminha: { tipo: 'encaminhamento', campo: 'especialidade', valor: (x) => x.texto },
};
export const viraPapel = (x: Pick<Achado, 'tipo'>): boolean => x.tipo in DO_TEXTO;
/** O rascunho desta consulta sai assinado no PIN que encerra: aberto, já não falta preparar. */
export const preparado = (x: Pick<Achado, 'tipo'>, papel: Pick<DocumentoCurto, 'situacao'> | undefined, aberta: boolean): boolean => viraPapel(x) && papel !== undefined && (aberta || papel.situacao !== 'rascunho');
export const tipoDoPapel = (x: Pick<Achado, 'tipo'>): ModeloDocumento['tipo'] | undefined => DO_TEXTO[x.tipo]?.tipo;

/** Os que saem em nome de quem atende, da profissão dela. */
export const modelosDeQuemAtende = (): Promise<ModeloDocumento[]> => le<{ itens: ModeloDocumento[] }>(`/documentos/modelos${busca({ area: sessao.areas[0] })}`).then((l) => l.itens.filter((m) => m.ativo && clinico(m)));
/** Os papéis de hoje desta pessoa: é o que diz se a frase da consulta já virou papel. */
export const papeisDeHoje = (paciente: Id, dia = sessao.hoje): Promise<DocumentoCurto[]> => le<Lista<DocumentoCurto>>(`/documentos?paciente_id=${paciente}&dia=${dia}`).then((l) => l.itens.filter((d) => d.situacao !== 'cancelado'));

/** O rascunho nasce ligado à consulta, com o que o texto já disse. Quem confere e emite é a pessoa. */
export function respostasDo(m: Pick<ModeloDocumento, 'perguntas'>, x: Achado | null): Record<string, string> {
  const q = x && DO_TEXTO[x.tipo];
  return q && m.perguntas.some((p) => chave(p) === q.campo) ? { [q.campo]: q.valor(x) } : {};
}
export const criaPapel = (atendimento: Id, paciente: Id, m: ModeloDocumento, x: Achado | null): Promise<Documento> =>
  pede<Documento>('POST', '/documentos', { id: uuid7(), paciente_id: paciente, modelo_id: m.id, atendimento_id: atendimento, campos: respostasDo(m, x) }, { repete: true });

interface Margem { ignorados: string[]; feitos: string[]; /** O dia de volta que a pessoa escolheu. */ volta: string }
const margens = new Map<Id, Margem>();
export function daConsulta(id: Id): Margem {
  let m = margens.get(id);
  if (!m) margens.set(id, (m = { ignorados: [], feitos: [], volta: '' }));
  return m;
}
