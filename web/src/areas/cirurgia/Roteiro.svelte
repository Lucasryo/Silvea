<script lang="ts">
  import Icone from '../../pecas/Icone.svelte';
  import { faltam, type Checagem, type Etapa, type Parada, type Situacao } from './regra';

  /** As três paradas de segurança. Nada aqui tranca a cirurgia: o que falta fica à vista, e quem decide é a equipe. */
  interface Props { roteiro: Etapa[]; checagem: Checagem; situacao: Situacao; edita: boolean; onmarca: (q: Parada, item: string, de: Event) => void }
  const { roteiro, checagem, situacao, edita, onmarca }: Props = $props();
  /** A parada do momento abre sozinha, enquanto ninguém escolhe outra. */
  let quis = $state<Parada | '' | null>(null);
  $effect(() => {
    void situacao;
    quis = null;
  });
  const daHora = $derived.by<Parada | ''>(() => {
    if (!edita) return '';
    if (situacao === 'preparo') return 'antes';
    const pausa = roteiro.find((e) => e.id === 'pausa');
    if (situacao === 'andando') return pausa && faltam(pausa, checagem) === pausa.itens.length ? 'pausa' : '';
    const fim = roteiro.find((e) => e.id === 'fim');
    return fim && faltam(fim, checagem) ? 'fim' : '';
  });
  const aberta = $derived(quis ?? daHora);
  const e = $derived(roteiro.find((x) => x.id === aberta));
</script>

<section aria-label="Roteiro de segurança">
  <div class="paradas">
    {#each roteiro as r (r.id)}{const f = $derived(faltam(r, checagem))}
      <button aria-expanded={aberta === r.id} onclick={() => (quis = aberta === r.id ? '' : r.id)}>
        <span class="fio" aria-hidden="true"><i style:transform="scaleX({1 - f / r.itens.length})"></i></span>
        <b>{r.titulo}</b><small>{f ? `${r.itens.length - f} de ${r.itens.length}` : 'Conferida'}</small>
      </button>
    {/each}
  </div>
  {#if e}{#key e.id}
    <div class="itens surge"><p class="apoio">{e.quando}</p>
      <ul>{#each e.itens as i (i.id)}{const on = $derived(checagem[e.id].includes(i.id))}
        <li><button class={{ on }} role="checkbox" aria-checked={on} disabled={!edita} onclick={(x) => onmarca(e.id, i.id, x)}><span class="caixa">{#if on}<Icone nome="certo" />{/if}</span>{i.texto}</button></li>{/each}</ul>
    </div>{/key}{/if}
</section>

<style>
  .paradas {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .paradas button {
    padding: 0 0 4px;
    text-align: left;
  }
  .paradas b,
  small {
    display: block;
  }
  .paradas b {
    font-weight: 550;
    line-height: 1.25;
  }
  .paradas [aria-expanded='true'] b {
    font-weight: 600;
  }
  .paradas button:hover b {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 4px;
  }
  small {
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .fio {
    display: block;
    height: 3px;
    margin-bottom: 8px;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
  }
  .fio i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: 0;
    transition: transform 320ms var(--curva);
  }
  .itens {
    margin-top: 12px;
    padding: 10px 6px 6px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
  }
  .itens p {
    padding: 0 10px 4px;
  }
  ul {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr));
  }
  li button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 48px;
    padding: 6px 10px;
    border-radius: var(--r);
    line-height: 1.3;
    touch-action: manipulation;
  }
  li button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  .caixa {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 1.5px solid var(--linha-forte);
    border-radius: 7px;
    transition: background-color 160ms, border-color 160ms;
  }
  .on .caixa {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .on {
    color: var(--tinta-2);
  }
</style>
