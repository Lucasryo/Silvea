<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import type { Orcamento, OrcamentoCurto } from '../dinheiro/tipos';
  import { le } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaCurto, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Itens from './Itens.svelte';
  import { chamar } from './regra';

  interface Props { o: OrcamentoCurto; de: Origem; onfecha: () => void; onvai: (q: 'resposta' | 'enviar' | 'montar' | 'celular' | 'conversa', o: Orcamento, de: Origem) => void }
  const { o, de, onfecha, onvai }: Props = $props();
  // svelte-ignore state_referenced_locally
  const id = o.id;
  const f = new Fonte(() => le<Orcamento>(`/orcamentos/${id}`));
  onMount(() => {
    void f.busca();
    return vigia(['orcamento'], f.busca);
  });
  const c = $derived(f.dado);
  let papel = $state.raw<Origem | null>(null);
  const DISSE: Record<string, string> = { fechou: 'Fechou', pensando: 'Está pensando', sem_resposta: 'Não respondeu', recusou: 'Não quis' };
  const dia = (q: string): string => { const p = partes(q, sessao.fuso).dia; return alta(p === sessao.hoje ? `hoje, ${horaDe(q, sessao.fuso)}` : diaCurto(p)); };
  /** O caminho do orçamento, do mais novo para o mais antigo. */
  const passos = $derived(
    c
      ? [
          ...(c.situacao === 'enviado' ? [{ q: '', t: chamar(c, sessao.hoje).t, s: 'próximo passo', vez: true }] : []),
          ...[
            ...c.contatos.map((x) => ({ q: x.quando, t: DISSE[x.resposta] ?? x.resposta, s: [x.texto, x.usuario && `anotado por ${primeiro(x.usuario.nome)}`].filter(Boolean).join(', '), vez: false })),
            ...(c.visto_em ? [{ q: c.visto_em, t: c.visto_vezes > 1 ? `Abriu ${c.visto_vezes} vezes` : 'Abriu', s: 'pelo celular', vez: false }] : []),
            ...(c.enviado_em ? [{ q: c.enviado_em, t: 'Enviado', s: '', vez: false }] : []),
            { q: c.criado_em, t: 'Montado', s: c.origem === 'arcada' ? 'pela arcada' : '', vez: false },
          ].sort((a, b) => Date.parse(b.q) - Date.parse(a.q)),
        ]
      : [],
  );
</script>

<Pop titulo={o.titulo} sub="{o.paciente.nome}{o.valido_ate && ['rascunho', 'enviado'].includes(c?.situacao ?? o.situacao) ? `, vale até ${diaCheio(o.valido_ate)}` : ''}" tipo="gaveta" largura={480} {de} {onfecha}>
  {#snippet children()}
    {#if c}
      {#if c.situacao === 'cancelado'}<p class="motivo"><b>Desfeito.</b> Nada a pagar por ele{c.motivo && c.motivo !== 'Desfeito' ? `. Motivo: ${c.motivo}` : ''}.</p>
        <ul class="era">{#each c.itens as x (x.ordem)}<li>{x.quantidade > 1 ? `${x.quantidade}x ` : ''}{x.descricao}</li>{/each}</ul>
      {:else}<Itens o={c} />{/if}
      {#if c.motivo && c.situacao === 'recusado'}<p class="motivo">Motivo: {c.motivo}{c.chamar_em ? `. Falar de novo ${diaFalado(c.chamar_em, sessao.hoje)}` : ''}</p>{/if}
      {#if c.situacao !== 'rascunho'}
        <h3>O caminho até aqui</h3>
        <ol>{#each passos as p, i (i)}<li class={['sobe', { vez: p.vez }]} style:--i={i}><span class="cresce"><b>{p.t}</b>{#if p.s}<small>{p.s}</small>{/if}</span><small>{p.q ? dia(p.q) : ''}</small></li>{/each}</ol>
      {/if}
      {#if c.aprovacao}<p class="motivo">O desconto espera aprovação. A mensagem e o papel saem depois dela.</p>
      {:else if c.situacao !== 'cancelado'}<button class="bt todo" onclick={(e) => (papel = origemDe(e))}>Ver no papel</button>{/if}
      <Aconteceu titulo="Desfazer um passo" vazio="Nada para desfazer." alvo={c.id} />
    {:else if f.erro}<p class="erro" role="alert">{f.erro}</p><button class="bt" onclick={f.busca}>Tentar de novo</button>
    {:else}<p class="apoio" role="status">Buscando a conta</p>{/if}
  {/snippet}
  {#snippet pe()}
    {#if c?.situacao === 'rascunho'}
      <button class="bt cresce" onclick={(e) => onvai('montar', c, origemDe(e))}>Continuar montando</button><button class="bt tinta cresce" data-foco onclick={(e) => onvai('enviar', c, origemDe(e))}>{c.aprovacao ? 'Aprovar e enviar' : 'Enviar'}</button>
    {:else if c?.situacao === 'enviado'}
      <button class="bt so" aria-label="Mensagem pronta" onclick={(e) => onvai('conversa', c, origemDe(e))}><Icone nome="conversa" /></button>
      <button class="bt so" aria-label="Levar para o celular da pessoa" onclick={(e) => onvai('celular', c, origemDe(e))}><Icone nome="celular" /></button>
      <button class="bt tinta cresce" onclick={(e) => onvai('resposta', c, origemDe(e))}>Registrar resposta</button>
    {:else if c?.situacao === 'recusado'}<button class="bt tinta cresce" onclick={(e) => onvai('resposta', c, origemDe(e))}>Registrar nova resposta</button>
    {:else if c?.situacao === 'fechado'}
      {#if sessao.pode('VerFinanceiro')}<button class="bt cresce" onclick={() => { pedidos.caixa = `${c.paciente.nome} orçamentos`; rota.vai('/caixa'); }}>Ver no caixa</button>{/if}
      <button class="bt cresce" onclick={(e) => onvai('celular', c, origemDe(e))}>Parcela no celular</button>
      {#if sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro')}<button class="bt tinta cresce" onclick={(e) => (pedidos.receber = { id: c.paciente.id, nome: c.paciente.nome, so: true, de: origemDe(e) })}>Receber</button>{/if}
    {/if}
  {/snippet}
</Pop>
{#if papel}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo={o.titulo} sub="Para {o.paciente.nome}" folhas={[{ nome: 'Orçamento', caminho: `/orcamentos/${id}/papel` }]} de={papel!} onfecha={() => (papel = null)} />{/await}{/if}

<style>
  .motivo {
    margin: 8px 0 0;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .era {
    margin: 12px 0 18px;
    color: var(--tinta-2);
  }
  .era li {
    padding: 4px 0;
  }
  .era li::before,
  .era li::after {
    content: none;
  }
  h3 {
    margin: 20px 0 10px;
  }
  ol {
    margin-bottom: 18px;
  }
  li {
    position: relative;
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding: 0 0 16px 26px;
  }
  li::before {
    content: '';
    position: absolute;
    left: 3px;
    top: 5px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--cor);
  }
  li::after {
    content: '';
    position: absolute;
    left: 6px;
    top: 15px;
    bottom: -5px;
    width: 4px;
    background: var(--suave);
  }
  li:last-child::after {
    display: none;
  }
  .vez::before {
    background: var(--papel);
    box-shadow: inset 0 0 0 3px var(--cor);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    font-size: 13px;
    color: var(--tinta-2);
  }
</style>
