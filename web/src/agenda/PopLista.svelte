<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Compromisso, Situacao } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import { fichas } from '../pecas/fichas.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import { agenda } from './estado.svelte';
  import Pede from './Pede.svelte';

  /** Lista curta de quem está no mesmo ponto do caminho, com o próximo passo ao lado. */
  interface Props { titulo: string; sub: string; ids: string[]; passo: [Situacao, string] | null; telefone?: boolean; de: Origem; onfecha: () => void; onabre: (c: Compromisso) => void }
  const { titulo, sub, ids, passo, telefone = false, de, onfecha, onabre }: Props = $props();
  const lista = $derived(ids.map((i) => agenda.comps.get(i)).filter((c): c is Compromisso => Boolean(c)));
  // svelte-ignore state_referenced_locally
  if (telefone) for (const c of lista.slice(0, 12)) fichas.busca(c.paciente.id);
</script>

<Pop {titulo} {sub} {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <ul>
      {#each lista as c, i (c.id)}
        {const feito = $derived(passo && c.situacao === passo[0])}
        {const fone = $derived(telefone ? fichas.de(c.paciente.id)?.telefone : null)}
        <li class="linha sobe" style:--i={i}>
          <Rosto nome={c.paciente.nome} t={40} />
          <div class="cresce">
            <h3><Pessoa id={c.paciente.id} nome={c.paciente.nome} /></h3>
            <p class="miudo">{alta(diaFalado(partes(c.inicio, sessao.fuso).dia, sessao.hoje))}, {horaDe(c.inicio, sessao.fuso)}, {agenda.prof(c.profissional_id)?.curto ?? ''}</p>
            {#if fone}<a class="fone" href="tel:{fone.replace(/\D/g, '')}">{fone}</a>{/if}
          </div>
          {#if feito}<span class="ok"><Icone nome="certo" />Feito</span>
          {:else if passo && (sessao.pode('MovimentarFila') || sessao.pode('EditarAgenda'))}{#if fone && passo[0] === 'confirmado'}<Pede {c} {fone} />{/if}<button class="bt" onclick={() => agenda.passa(c.id, passo[0])}>{passo[1]}</button>
          {:else}<button class="bt" onclick={() => { fecha(); setTimeout(() => onabre(c), 150); }}>Abrir</button>{/if}
        </li>
      {:else}<li class="apoio">Ninguém aqui agora.</li>{/each}
    </ul>
  {/snippet}
</Pop>

<style>
  li {
    padding: 10px 0;
    border-bottom: 1px solid var(--linha);
  }
  li:last-child {
    border: 0;
  }
  .bt {
    font-size: 13px;
    padding-inline: 14px;
  }
  .fone {
    display: inline-block;
    padding: 4px 0;
    color: var(--link);
    font-size: 13px;
    font-weight: 600;
  }
  .ok {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--feito);
    font-size: 13px;
    font-weight: 600;
    animation: sobe 320ms var(--curva);
  }
</style>
