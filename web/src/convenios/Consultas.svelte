<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { lista, plural, semAcento } from '../nucleo/texto';
  import Acha from '../pecas/novas/Acha.svelte';
  import { lugarNo, quemVeio } from './regra';
  import type { LinhaDele, Numeros } from './tipos';

  /** Quem veio por este convênio e quando. Cada linha é uma pessoa, e cada ponto, um dia dela aqui dentro. */
  interface Props { n: Numeros; l: LinhaDele[]; quando: string }
  const { n, l, quando }: Props = $props();
  let busca = $state('');
  let quantos = $state(40);
  const quem = $derived(quemVeio(l));
  const v = $derived(quem.filter((q) => semAcento(q.nome).includes(semAcento(busca).trim())));
  const hoje = $derived(sessao.hoje >= n.de && sessao.hoje < n.ate ? lugarNo(sessao.hoje, n.de, n.ate) : null);
  /** Visita que acabou e não está no extrato: retorno que não se cobra, ou alguém ainda não levou para a conta. */
  const semConta = $derived(Math.max(0, n.consultas - new Set(l.flatMap((x) => x.compromisso_id ?? [])).size));
  const pessoas = $derived(pal.bicho ? plural(n.pacientes, 'animal', 'animais') : plural(n.pacientes, 'pessoa', 'pessoas'));
</script>

<section class="alto">
  <h2>{n.consultas ? `${plural(n.consultas, 'consulta feita', 'consultas feitas')} ${quando}, de ${pessoas}.` : `Nenhuma consulta terminou ${quando}.`}</h2>
  <p class="apoio">{[n.faltas && `${plural(n.faltas, 'falta', 'faltas')} no período`, n.fichas && `${plural(n.fichas, 'ficha ligada', 'fichas ligadas')} a este convênio hoje`].filter(Boolean).join(', ')}{n.faltas || n.fichas ? '.' : ''}</p>
</section>

{#if quem.length}
  <div class="topo"><h3>Quem veio e já está na conta</h3>{#if quem.length > 8}<Acha nome="Procurar pessoa" dica="Nome" bind:valor={busca} />{/if}</div>
  <div class={['mapa', { denso: Date.parse(n.ate) - Date.parse(n.de) > 60 * 86_400_000 }]}>
    <p class="regua" aria-hidden="true"><span>{diaCurto(n.de)}</span><span>{diaCurto(n.ate)}</span></p>
    <ul>
      {#each v.slice(0, quantos) as q, i (q.id)}
        <li class="sobe" style:--i={Math.min(i, 12)}>
          {#snippet dentro()}<span class="quem"><b class="corta">{q.nome}</b><small class="corta">{q.servicos.join(', ')}</small></span>
            <span class="tempo">{#if hoje !== null}<i class="agora" style:left="{hoje}%"></i>{/if}{#each q.dias as d, k (d)}<i class="dia" style:left="{lugarNo(d, n.de, n.ate)}%" style:--k={Math.min(k, 12)} title={diaCurto(d)}></i>{/each}<span class="so-leitor">Veio em {lista(q.dias.map(diaCurto))}</span></span>
            <span class="vezes">{plural(q.dias.length, 'vez', 'vezes')}</span>{/snippet}
          {#if sessao.pode('VerFichaPaciente')}<a href="/pacientes/{q.id}" {@attach liga}>{@render dentro()}</a>{:else}<p>{@render dentro()}</p>{/if}
        </li>
      {:else}<li class="nada">Ninguém com esse nome.</li>{/each}
    </ul>
  </div>
  {#if v.length > quantos}<button class="bt mais" onclick={() => (quantos += 40)}>Mostrar mais {Math.min(40, v.length - quantos)}</button>{/if}
{/if}
{#if semConta}<p class="apoio">{plural(semConta, 'consulta fica', 'consultas ficam')} fora deste desenho: não {semConta === 1 ? 'tem' : 'têm'} cobrança, por ser retorno ou porque ninguém levou para a conta ainda. <a class="trecho" href="/convenios" {@attach liga}>Ver o que falta cobrar</a></p>{/if}

<style>
  .alto {
    display: grid;
    gap: 8px;
  }
  .alto h2 {
    max-width: 60ch;
    font-size: clamp(20px, 2.4vw, 26px);
    font-weight: 650;
    letter-spacing: -0.025em;
    line-height: 1.22;
    text-wrap: balance;
  }
  .topo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: var(--alvo);
  }
  .mapa {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .regua,
  li > a,
  li > p {
    display: grid;
    grid-template-columns: minmax(0, 240px) minmax(0, 1fr) 64px;
    align-items: center;
    gap: 20px;
    padding: 0 18px;
  }
  .regua {
    display: flex;
    justify-content: space-between;
    margin-left: 260px;
    margin-right: 84px;
    padding-block: 7px;
    color: var(--tinta-3);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  li > a,
  li > p {
    min-height: 52px;
    border-top: 1px solid var(--linha);
  }
  li > a:hover {
    background: var(--nevoa);
  }
  .quem {
    min-width: 0;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .tempo {
    position: relative;
    height: 20px;
    background: linear-gradient(var(--linha), var(--linha)) 0 50% / 100% 2px no-repeat;
  }
  .dia {
    position: absolute;
    top: 5px;
    width: 10px;
    height: 10px;
    margin-left: -5px;
    border-radius: 50%;
    background: var(--tinta);
    box-shadow: 0 0 0 2px var(--papel);
    animation: cai 420ms var(--curva) backwards;
    animation-delay: calc(80ms + var(--k) * 45ms);
  }
  /* No ano os dias se encostam: menores e translúcidos, o acúmulo aparece no escuro do ponto. */
  .denso .dia {
    top: 6px;
    width: 8px;
    height: 8px;
    margin-left: -4px;
    box-shadow: none;
    opacity: 0.5;
  }
  li > a:hover .dia {
    background: var(--cor);
    box-shadow: 0 0 0 2px var(--nevoa);
  }
  .agora {
    position: absolute;
    inset: -6px auto;
    width: 2px;
    margin-left: -1px;
    background: var(--cor);
    opacity: 0.55;
  }
  @keyframes cai {
    from {
      opacity: 0;
      transform: translateY(-9px) scale(0.5);
    }
  }
  .vezes {
    color: var(--tinta-2);
    font-size: 13px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .nada {
    padding: 16px 18px;
    color: var(--tinta-2);
  }
  .mais {
    justify-self: start;
  }
  @media (max-width: 760px) {
    li > a,
    li > p {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 4px 14px;
      padding: 11px 16px 9px;
    }
    .tempo {
      grid-row: 2;
      grid-column: 1 / -1;
      margin-inline: 5px;
    }
    .regua {
      margin-inline: 0;
    }
  }
</style>
