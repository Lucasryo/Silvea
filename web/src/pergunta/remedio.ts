import { estaEscrita, semAlergia } from '../atendimento/alergia';
import { le, busca } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import { alta, diaCheio, partes } from '../nucleo/tempo';
import { plural, primeiro } from '../nucleo/texto';
import type { AlergiaEscrita, Id, Instante, Negada } from '../nucleo/tipos';
import type { DeRemedio } from './dito';
import { achou, deQuem, quemE, type DeQuem } from './quem';
import type { Linha, Resposta } from './responde';

interface Duvida {
  itens: { id: Id; nome: string; unidade: string }[];
  substancias: string[];
  listas: string[];
  tipo: 'simples' | 'antibiotico' | 'controlado';
  paciente: null | {
    id: Id; nome: string; perguntada: { em: Instante; por: string } | null;
    alergias: { substancia: string; informada: boolean }[];
    escritas?: AlergiaEscrita[];
    negada_no_texto?: Negada | null;
    em_uso: { nome: string; dia: string }[];
    avisos: { tipo: 'alergia' | 'repetido' | 'especie'; texto: string; trava: boolean }[];
  };
}
/** A página oficial da Anvisa. O nome do remédio não vai no endereço. */
const BULA = 'https://www.gov.br/anvisa/pt-br/sistemas/bulario-eletronico';
const bula = { fonte: 'a bula na Anvisa', abre: () => void window.open(BULA, '_blank', 'noopener,noreferrer') };
const NAO_CRUZA = 'A Silvea ainda não cruza um remédio com outro: isso está na bula.';
const DE_GENTE = (): string => (sessao.areas.includes('veterinaria') ? ' A bula da Anvisa é de uso em gente.' : '');
const lista = (v: string[]): string => v.join(', ').replace(/, ([^,]*)$/, ' e $1');
const semTamanho = (n: string): string => n.split(/\s+\d|,/)[0]!.trim();

/** Informa e mostra de onde veio. Não diz dose nem diz que pode: quem decide é quem assina. */
export async function responde(d: DeRemedio, de: DeQuem | null): Promise<Resposta> {
  if (d.quer === 'junto') return { frase: 'Ainda não sei cruzar um remédio com outro.', sub: 'Na bula de cada um, procure a parte de interações. O que eu aviso é alergia da ficha e remédio repetido.', linhas: [], mais: 0, ...bula };
  const precisa = d.quer === 'posso' || d.quer === 'usa' || d.quer === 'dose';
  const q = precisa ? await quemE(d.quem, de) : null;
  // "Dose para sinusite" não é nome de ninguém: a resposta sai do catálogo, e diz que não conferiu a ficha.
  const semFicha = d.quer === 'dose' && q && !achou(q) && !q.linhas.length ? `Não achei ${alta(d.quem)} no cadastro, então não conferi alergia. ` : '';
  const p = semFicha ? null : q;
  if (p && !achou(p)) return p;
  if (d.quer === 'usa' && !p) return deQuem();
  const r = await le<Duvida>(`/medicamentos/duvida${busca({ busca: d.nome, paciente_id: p?.id })}`);
  const f = r.paciente, eu = f ? primeiro(f.nome) : '';
  const alergias: Linha[] = f?.alergias.length ? [{ id: 'a', nome: 'Alergia', sub: lista(f.alergias.map((x) => `${x.substancia}${x.informada ? ' (informou, falta conferir)' : ''}`)) }] : [];
  const usa: Linha[] = (f?.em_uso ?? []).map((x, i) => ({ id: `u${i}`, nome: x.nome, sub: `receita de ${x.dia}` }));
  const perguntou = !f || f.alergias.length ? '' : f.perguntada ? `Sem alergia: ${f.perguntada.por} perguntou em ${diaCheio(partes(f.perguntada.em, sessao.fuso).dia)}.` : f.escritas?.length ? `${f.escritas.map(estaEscrita).join('. ')}, e a ficha não tem: confira.` : `${semAlergia(null, false, f.negada_no_texto)}.`;
  /** O que a ficha tem contra vem antes de qualquer outra coisa. */
  const pior = f && (f.avisos.find((x) => x.trava) ?? f.avisos.find((x) => x.tipo === 'alergia') ?? f.avisos[0]);
  const base = { mais: 0, clinica: true, ...(p && { quem: p }) };
  if (d.quer === 'usa') return { ...base, frase: usa.length ? `${eu} usa ${plural(usa.length, 'remédio', 'remédios')} pelas receitas daqui.` : `Nada em uso pelas receitas daqui.`, sub: `Remédio de outro lugar não aparece: pergunte. ${perguntou}`.trim(), linhas: [...alergias, ...usa], fonte: 'Ficha', abre: () => void import('../nucleo/rota.svelte').then((m) => m.rota.vai(`/pacientes/${p!.id}`)) };

  const nome = alta(r.itens.length ? semTamanho(r.itens[0]!.nome) : d.nome);
  const tamanhos: Linha[] = r.itens.map((x) => ({ id: x.id, nome: x.nome, sub: x.unidade }));
  const cabe = (v: Linha[]): Linha[] => v.slice(0, 6);
  const quantas = tamanhos.length >= 20 ? 'Mais de 20 no catálogo' : `${plural(tamanhos.length, 'apresentação', 'apresentações')} no catálogo`;
  const folha = { simples: 'sai em receita simples', antibiotico: 'é antibiótico: a farmácia fica com uma via', controlado: `é controlado${r.listas.length ? `, lista ${lista(r.listas)}` : ''}` }[r.tipo];
  if (!r.itens.length && !f?.avisos.length) return { ...base, cuidado: alergias.length > 0, frase: `Não achei ${nome} no catálogo.`, sub: `Tente pela substância, sem a marca. ${perguntou}`.trim(), linhas: alergias, ...bula };
  if (d.quer === 'dose') {
    const dela = f?.alergias.length ? `${eu} tem alergia a ${lista(f.alergias.map((x) => x.substancia))}.` : '';
    return {
      ...base, cuidado: Boolean(pior || dela), frase: pior ? pior.texto : dela || `A dose de ${nome} quem define é você.`,
      sub: `${semFicha}${perguntou ? `${perguntou} ` : ''}${pior || dela ? `A dose de ${nome} quem define é você, e eu` : 'Eu'} não sugiro dose. A posologia está na bula.${DE_GENTE()}`,
      linhas: cabe([...(pior ? alergias : []), ...usa.map((x) => ({ ...x, nome: `Usa ${x.nome}` })), ...tamanhos]), ...bula,
    };
  }
  if (!f) return { ...base, frase: `${nome} ${folha}.`, sub: `${quantas}.${d.quer === 'posso' ? ' Diga para quem, e eu confiro a ficha.' : ''}${DE_GENTE()}`, linhas: cabe(tamanhos), ...bula };

  const outros: Linha[] = f.avisos.filter((x) => x !== pior).map((x, i) => ({ id: `v${i}`, nome: 'Veja também', sub: x.texto }));
  return {
    ...base, cuidado: Boolean(pior),
    frase: pior ? pior.texto : `Na ficha de ${eu} não há nada contra ${nome}.`,
    sub: [pior?.trava ? 'Para sair assim, a receita pede uma justificativa escrita.' : '', perguntou, NAO_CRUZA, sessao.areas.includes('veterinaria') ? 'Também não sei o que faz mal a cada espécie.' : '', 'Quem decide é você.'].filter(Boolean).join(' '),
    linhas: cabe([...outros, ...alergias, ...usa.map((x) => ({ ...x, nome: `Usa ${x.nome}` })), { id: 'f', nome, sub: `${folha}. ${quantas}` }]),
    ...bula,
  };
}
