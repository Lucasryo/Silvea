import { agenda } from '../agenda/estado.svelte';
import { atendimento } from '../atendimento/linha';
import { le } from '../nucleo/api';
import { conversas } from '../nucleo/conversas.svelte';
import { pedidos } from '../nucleo/pedidos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Compromisso, Id, Paciente, Receita } from '../nucleo/tipos';
import type { Contexto } from './entende';

/** De quem é a tela aberta: é o "ela" da frase, e quem fica quando a frase não diz ninguém. */
export interface Aberto { id: Id; nome: string; de: string; consulta: Id | null }
/** Tudo que o entendedor e o cartão sabem no momento em que a pessoa fala. */
export interface Mundo extends Contexto {
  aberto: Aberto | null;
  /** O horário de que a conversa vinha falando: "muda para as 15h" é nele. */
  horario?: Compromisso | undefined;
}

/** Quem pede exame no papel. Psicologia e estética não pedem: o pedido nem é entendido. */
const PEDE_EXAME = new Set(['medica', 'odonto', 'veterinaria', 'nutricao']);
/** Atestado que afasta por dias. Na veterinária e na psicologia ele existe, e não conta dias. Nas outras, não existe. */
const AFASTA = new Set(['medica', 'odonto', 'fisioterapia', 'fono']);
const ATESTA = new Set(['veterinaria', 'psicologia']);

export function contexto(): Contexto {
  const u = sessao.eu!.usuario;
  return {
    hoje: sessao.hoje, minuto: sessao.minuto, pode: (p) => sessao.pode(p), tem: (m) => sessao.tem(m),
    receita: Boolean(sessao.sistema.receita), exame: sessao.areas.some((a) => PEDE_EXAME.has(a)),
    atesta: sessao.areas.some((a) => AFASTA.has(a)) ? 'dias' : sessao.areas.some((a) => ATESTA.has(a)) ? 'texto' : false,
    eu: { id: u.id, profissional_id: u.profissional_id ?? null }, sozinho: sessao.jeito === 'sozinho',
    equipe: conversas.gente,
    profissionais: agenda.profissionais, tipos: agenda.tipos,
  };
}

/** Quem está na tela, ou com a pessoa agora. Sem ninguém, a frase tem que dizer. */
export async function quemAberto(): Promise<Aberto | null> {
  const [raiz, id] = rota.pedacos;
  const nomeDe = (p: { nome: string; nome_social?: string | null }): string => p.nome_social ?? p.nome;
  try {
    if (id && raiz === 'atendimento' && sessao.pode('VerProntuario')) {
      const a = await atendimento(id);
      return { id: a.paciente.id, nome: nomeDe(a.paciente), de: 'da consulta aberta', consulta: a.situacao === 'aberto' && a.profissional.id === sessao.eu?.usuario.profissional_id ? a.id : null };
    }
    if (id && raiz === 'pacientes' && sessao.pode('VerFichaPaciente')) {
      const p = await le<Paciente>(`/pacientes/${id}`);
      return { id: p.id, nome: nomeDe(p), de: 'da ficha aberta', consulta: null };
    }
    if (id && raiz === 'receita' && sessao.pode('VerProntuario')) {
      const r = await le<Receita>(`/receitas/${id}`);
      return { id: r.paciente.id, nome: nomeDe(r.paciente), de: 'da receita aberta', consulta: r.atendimento_id };
    }
  } catch {
    /* sem a tela aberta, ainda vale quem está em consulta */
  }
  const meu = sessao.eu?.usuario.profissional_id;
  const c = meu ? agenda.doDia(sessao.hoje).find((x) => x.situacao === 'atendimento' && x.profissional_id === meu) : undefined;
  return c ? { id: c.paciente.id, nome: c.paciente.nome, de: 'com você agora', consulta: pedidos.consulta?.paciente === c.paciente.id ? pedidos.consulta.id : null } : null;
}
