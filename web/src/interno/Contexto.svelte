<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import type { OrcamentoCurto } from '../dinheiro/tipos';
  import type { Tarefa } from '../gestao/tipos';
  import { le } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, anos, diaCheio, diaFalado, horaDe, idade, partes } from '../nucleo/tempo';
  import { reais } from '../nucleo/dinheiro';
  import type { DocumentoCurto, Id, Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import { fichas } from '../pecas/fichas.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  /** De quem se fala: quando vem, como ligar e o que ficou em aberto. Cada um só vê o que já podia ver. */
  const { id, nome, onresponde }: { id: Id; nome: string; onresponde?: (() => void) | undefined } = $props();
  interface Aberto { k: string; icone: NomeIcone; t: string; s: string; faz: () => void }
  let abertos = $state.raw<Aberto[] | null>(null);
  const f = $derived(fichas.de(id));
  const hoje = $derived(agenda.doDia(sessao.hoje).filter((c) => c.paciente.id === id).at(-1));
  const vencido = $derived(Boolean(f?.convenio_validade && f.convenio_validade < sessao.hoje));
  const vez = $derived.by(() => {
    const h = (q: string): string => horaDe(q, sessao.fuso);
    if (hoje?.situacao === 'atendimento') return { t: 'Em atendimento agora', s: `com ${agenda.prof(hoje.profissional_id)?.nome ?? 'a equipe'}` };
    if (hoje?.situacao === 'chegou') return { t: `Na recepção${hoje.chegou_em ? ` desde ${h(hoje.chegou_em)}` : ''}`, s: `${h(hoje.inicio)} com ${agenda.prof(hoje.profissional_id)?.nome ?? 'a equipe'}` };
    const c = f?.proximo;
    if (c) return { t: `${alta(diaFalado(partes(c.inicio, sessao.fuso).dia, sessao.hoje))}, ${h(c.inicio)}`, s: [agenda.nomeTipo(c.tipo_id), agenda.prof(c.profissional_id)?.nome].filter(Boolean).join(' com ') };
    return { t: f ? 'Nada marcado' : 'Buscando', s: hoje?.situacao === 'finalizado' ? `Atendido hoje, ${h(hoje.inicio)}` : '' };
  });
  $effect(() => {
    const x = id;
    fichas.busca(x);
    abertos = null;
    const nada = { itens: [] };
    // Três perguntas curtas. A que a pessoa não pode fazer nem sai daqui.
    void Promise.all([
      le<Lista<Tarefa>>('/tarefas').catch(() => nada),
      sessao.pode('VenderPacote') ? le<Lista<OrcamentoCurto>>(`/orcamentos?paciente_id=${x}`).catch(() => nada) : nada,
      sessao.pode('VerDocumentos') ? le<Lista<DocumentoCurto>>(`/documentos?paciente_id=${x}&situacao=aguarda_paciente`).catch(() => nada) : nada,
    ]).then(([t, o, d]) => {
      if (x !== id) return;
      abertos = [
        ...(t as Lista<Tarefa>).itens.filter((k) => k.paciente?.id === x).map((k) => ({ k: k.id, icone: 'lista' as const, t: k.texto, s: [k.para && `com ${k.para.nome}`, k.prazo && `${diaFalado(partes(k.prazo, sessao.fuso).dia, sessao.hoje)}, ${horaDe(k.prazo, sessao.fuso)}`].filter(Boolean).join('. '), faz: () => rota.vai('/interno/tarefas') })),
        ...(o as Lista<OrcamentoCurto>).itens.filter((k) => k.situacao === 'enviado').map((k) => ({ k: k.id, icone: 'carteira' as const, t: k.titulo, s: `Orçamento de ${reais(k.a_pagar)}${k.chamar_em ? `, chamar ${diaFalado(k.chamar_em, sessao.hoje).toLowerCase()}` : ', sem resposta'}`, faz: () => rota.vai(`/orcamentos/${k.id}`) })),
        ...(d as Lista<DocumentoCurto>).itens.map((k) => ({ k: k.id, icone: 'documento' as const, t: k.titulo, s: 'Espera a assinatura do paciente', faz: () => rota.vai(`/documentos/${k.id}`) })),
      ];
    });
  });
</script>

<section aria-label="Sobre {nome}">
  <header><Rosto {nome} t={40} /><div class="cresce"><h2>{nome}</h2><small>{f ? [anos(idade(f.nascimento, sessao.hoje)), f.convenio ?? 'Particular'].filter(Boolean).join(', ') : 'Buscando a ficha'}</small></div></header>
  {#if vencido}<p class="etiqueta atencao">Convênio venceu em {diaCheio(f!.convenio_validade!)}</p>{/if}
  <dl>
    <div><dt>{hoje?.situacao === 'atendimento' || hoje?.situacao === 'chegou' ? 'Agora' : 'Próxima vez'}</dt><dd>{vez.t}{#if vez.s}<small>{vez.s}</small>{/if}</dd></div>
    <div><dt>Telefone</dt><dd>{#if f?.telefone}<a href="tel:{f.telefone.replace(/\D/g, '')}">{f.telefone}</a>{:else}{f ? 'Sem telefone na ficha' : ''}{/if}</dd></div>
  </dl>
  <div class="botoes">
    {#if onresponde}<button class="bt" onclick={onresponde}><Icone nome="conversa" t={16} />Citar</button>{/if}
    {#if sessao.pode('EditarAgenda')}<button class="bt" onclick={() => { pedidos.marcar = { paciente: { id, nome } }; rota.vai('/agenda'); }}><Icone nome="agenda" t={16} />Marcar</button>{/if}
    <button class="bt" onclick={() => rota.vai(`/pacientes/${id}`)}><Icone nome="pessoa" t={16} />Ficha</button>
  </div>
  <h3>Em aberto</h3>
  {#if abertos?.length}<ul>{#each abertos as a, i (a.k)}<li class="sobe" style:--i={i}><button onclick={a.faz}><Icone nome={a.icone} t={17} /><span class="cresce"><b>{a.t}</b><small>{a.s}</small></span><Icone nome="dir" t={14} /></button></li>{/each}</ul>
  {:else}<p class="apoio">{abertos ? 'Nada em aberto.' : 'Buscando'}</p>{/if}
</section>

<style>
  section {
    display: grid;
    gap: 12px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 11px;
  }
  h2 {
    font-size: 15px;
    line-height: 1.25;
  }
  .etiqueta {
    justify-self: start;
  }
  dl {
    display: grid;
    gap: 9px;
    padding: 12px 0;
    border-block: 1px solid var(--linha);
  }
  dl > div {
    display: grid;
    grid-template-columns: 84px minmax(0, 1fr);
    gap: 10px;
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd {
    font-weight: 600;
  }
  dd a {
    color: var(--link);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .botoes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .botoes .bt {
    flex: 1 1 auto;
    padding-inline: 10px;
  }
  h3 {
    margin-top: 4px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  ul {
    margin: -6px 0 0;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 48px;
    padding: 6px 8px;
    border-radius: var(--r);
    text-align: left;
  }
  li button:hover {
    background: var(--nevoa);
  }
  li :global(svg) {
    flex: none;
    color: var(--tinta-3);
  }
  b {
    display: block;
    font-weight: 600;
    line-height: 1.3;
  }
</style>
