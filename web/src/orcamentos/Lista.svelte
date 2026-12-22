<script lang="ts">
  import type { Coluna, OrcamentoCurto, Quadro } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Lote from '../pecas/novas/Lote.svelte';
  import { Marca } from '../pecas/novas/marca.svelte';
  import Ordem from '../pecas/novas/Ordem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Chance from './Chance.svelte';
  import { COLUNAS, quandoCurto, respondeu, type Abre, type Vivo } from './regra';

  /** Os mesmos orçamentos em linhas, para procurar, ordenar e mandar mensagem a vários. */
  interface Props { q: Quadro; soltos: OrcamentoCurto[]; passa: (o: OrcamentoCurto) => boolean; vivo: Vivo | null; onabre: (q: Abre, o: OrcamentoCurto, de: Origem) => void; onfila: (v: OrcamentoCurto[], de: Origem) => void }
  const { q, soltos, passa, vivo, onabre, onfila }: Props = $props();
  type Parte = Coluna | 'todos' | 'soltos';
  type Por = 'quem' | 'enviado' | 'chance' | 'quando' | 'valor';
  let parte = $state<Parte>('todos');
  let ordem = $state<{ por: Por; desce: boolean }>({ por: 'quando', desce: false });
  const NOMES: Record<Coluna, [string, string]> = { hoje: ['Chamar hoje', 'cor'], adiante: ['Mais adiante', ''], fecharam: ['Fechou', 'feito'], recusaram: ['Não fechou', ''] };
  const todos = $derived([
    ...COLUNAS.flatMap((c) => q[c.v].map((o) => ({ o, c: c.v as Coluna | 'soltos', selo: NOMES[c.v] }))),
    ...soltos.map((o) => ({ o, c: 'soltos' as const, selo: ['Por terminar', 'atencao'] as [string, string] })),
  ]);
  const abas = $derived<{ v: Parte; t: string; n: number; ponto?: boolean }[]>([
    { v: 'todos', t: 'Todos', n: todos.length },
    ...COLUNAS.map((c) => ({ v: c.v, t: c.t, n: q.somas[c.v].n, ponto: Boolean(vivo && q[c.v].some((o) => o.id === vivo.o.id)) })),
    ...(soltos.length ? [{ v: 'soltos' as const, t: 'Por terminar', n: soltos.length }] : []),
  ]);
  const GRUPO: Record<string, number> = { hoje: 0, adiante: 1, soltos: 2, recusaram: 3, fecharam: 4 };
  const v = $derived.by(() => {
    const s = ordem.desce ? -1 : 1;
    const chave = (x: (typeof todos)[number]): string | number =>
      ordem.por === 'quem' ? x.o.paciente.nome : ordem.por === 'valor' ? x.o.a_pagar : ordem.por === 'chance' ? (x.o.chance ?? -1) : ordem.por === 'enviado' ? (x.o.enviado_em ?? '') : `${GRUPO[x.c]}${x.o.chamar_em ?? x.o.respondido_em ?? ''}`;
    return todos.filter((x) => (parte === 'todos' || x.c === parte) && passa(x.o)).sort((a, b) => {
      const [p, r] = [chave(a), chave(b)];
      return s * (typeof p === 'number' && typeof r === 'number' ? p - r : String(p).localeCompare(String(r), 'pt-BR'));
    });
  });
  const PAGINA = 50;
  let quantos = $state(PAGINA);
  const vistos = $derived(v.slice(0, quantos));
  const marca = new Marca();
  const falaveis = $derived(vistos.filter((x) => x.o.situacao === 'enviado' || x.o.situacao === 'recusado').map((x) => x.o.id));
  const marcados = $derived(todos.filter((x) => marca.ids.has(x.o.id)).map((x) => x.o));
  const muda = (o: { por: Por; desce: boolean }): void => void (ordem = o);
</script>

<Abas nome="Parte do quadro" opcoes={abas} valor={parte} onmuda={(p) => { parte = p; quantos = PAGINA; }} />
{#if v.length}
  <Tabela nome="Orçamentos" vez={vistos}>
    {#snippet alto()}
      <th class="marca"><Caixinha nome="Marcar todos" sim={falaveis.length > 0 && falaveis.every((x) => marca.ids.has(x))} meio={marcados.length > 0} onmuda={() => marca.tudo(falaveis)} /></th>
      <Ordem v="quem" {ordem} onmuda={muda}><Icone nome="pessoa" t={14} />Paciente</Ordem>
      <Ordem v="enviado" class="larga" {ordem} onmuda={muda}>Enviado</Ordem>
      <Ordem v="chance" class="larga" {ordem} onmuda={muda}>Chance</Ordem>
      <Ordem v="quando" {ordem} onmuda={muda}><Icone nome="agenda" t={14} />Próximo passo</Ordem>
      <th>Estado</th><Ordem v="valor" class="num" {ordem} onmuda={muda}>Valor</Ordem><th class="acao"><span class="so-leitor">Ação</span></th>
    {/snippet}
    {#snippet linhas()}
      {#each vistos as { o, c, selo } (o.id)}
        {const k = $derived(quandoCurto(o, sessao.hoje))}
        <tr data-id={o.id} class={['toca', { sim: marca.ids.has(o.id), vivo: vivo?.o.id === o.id }]} onclick={naLinha((e) => onabre('ver', o, origemDe(e.target as Element)))}>
          <td class="marca">{#if falaveis.includes(o.id)}<Caixinha nome="Marcar {o.paciente.nome}" sim={marca.ids.has(o.id)} onmuda={(t) => marca.toca(o.id, falaveis, t)} />{/if}</td>
          <td class="um"><button class="nome" onclick={(e) => onabre('ver', o, origemDe(e))}>{o.paciente.nome}<span>{o.titulo}</span></button></td>
          <td class="larga apagado">{o.enviado_em ? diaCurto(partes(o.enviado_em, sessao.fuso).dia) : ''}</td>
          <td class="larga">{#if o.chance !== null}<Chance v={o.chance} onabre={(e) => onabre('chance', o, origemDe(e))} />{/if}</td>
          <td class="tres apagado"><span class={{ tarde: o.situacao === 'enviado' && k.tarde }}>{vivo?.o.id === o.id ? vivo.t : o.situacao === 'enviado' ? k.t : o.situacao === 'rascunho' ? 'Terminar e enviar' : o.situacao === 'recusado' && o.chamar_em ? `Chamar em ${diaCurto(o.chamar_em)}` : respondeu(o, sessao.fuso, sessao.hoje)}</span></td>
          <td class="quatro"><span class="etiqueta {selo[1]}">{selo[0]}</span></td>
          <td class="num dois">{reais(o.a_pagar)}</td>
          <td class="acao">{#if c === 'soltos'}<button class="bt" onclick={(e) => onabre('ver', o, origemDe(e))}>Continuar</button>{:else if o.situacao !== 'fechado'}<button class="bt" aria-label="Registrar a resposta de {o.paciente.nome}" onclick={(e) => onabre('resposta', o, origemDe(e))}>Resposta</button>{/if}</td>
        </tr>
      {/each}
    {/snippet}
  </Tabela>
  <div class="linha pe"><p class="apoio">{plural(v.length, 'orçamento', 'orçamentos')}, {reais(v.reduce((t, x) => t + x.o.a_pagar, 0))}. Quem respondeu fica aqui por 30 dias.</p>{#if v.length > quantos}<button class="bt" onclick={() => (quantos += PAGINA)}>Mostrar mais {Math.min(PAGINA, v.length - quantos)}</button>{/if}</div>
{:else}<p class="nada">{todos.length ? 'Nada com esse filtro.' : 'Os orçamentos que você montar e enviar aparecem aqui, com o dia de chamar cada pessoa.'}</p>{/if}

{#if marcados.length}
  <Lote diz={plural(marcados.length, 'marcado', 'marcados')} sub={reais(marcados.reduce((t, o) => t + o.a_pagar, 0))} onlimpa={() => marca.limpa()}>
    <button class="bt tinta" onclick={(e) => { onfila(marcados, origemDe(e)); }}><Icone nome="conversa" t={16} />{marcados.length === 1 ? 'Ler a mensagem' : 'Ler as mensagens'}</button>
  </Lote>
{/if}

<style>
  .tarde {
    color: var(--atencao);
    font-weight: 550;
  }
  .vivo {
    background: var(--ambar-suave);
    box-shadow: inset 3px 0 var(--ambar);
  }
  .acao .bt {
    min-width: 82px;
  }
  .pe {
    min-height: 40px;
  }
  .nada {
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
</style>
