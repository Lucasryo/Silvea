<script lang="ts">
  import { lista, plural } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import { alta, DIZ, faceNome } from './dados';
  import { entende, junta, type Achado } from './ditado';
  import type { Arcada } from './estado.svelte';

  /** O exame em frase vira dente marcado, depois que a pessoa confere. A leitura é por regras e não sai do aparelho. */
  interface Props { a: Arcada; onle: (l: Achado[]) => void }
  const { a, onle }: Props = $props();
  let texto = $state('');
  let fora = $state<string[]>([]);
  const achou = $derived(entende(texto));
  const vale = $derived(achou.filter((x) => !fora.includes(x.id)));
  $effect(() => onle(vale));
  function anota(): void {
    const l = vale;
    texto = '';
    fora = [];
    a.anota(junta(a.dentes, l), `${plural(l.length, 'dente anotado', 'dentes anotados')}.`);
  }
</script>

<section class={['cartao', { vivo: texto }]}>
  <div class="linha">
    <span class="gota"><Gota t={26} /></span>
    <textarea class="entrada" rows={texto ? 3 : 1} aria-label="Escreva ou dite o exame" placeholder="Escreva ou dite o exame" bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey && vale.length) { e.preventDefault(); anota(); } else if (e.key === 'Escape') { texto = ''; } }}></textarea>
  </div>
  {#if !texto}<p class="miudo">Assim: 46 cárie oclusal e distal, 36 ausente. Para ditar, use o microfone do teclado.</p>
  {:else if achou.length}
    <div class="achou" role="group" aria-label="O que a Silvea leu">
      {#each achou as x, i (x.id)}
        <label class="sobe" style:--i={i}>
          <input type="checkbox" checked={!fora.includes(x.id)} onchange={() => (fora = fora.includes(x.id) ? fora.filter((q) => q !== x.id) : [...fora, x.id])} />
          <b>{x.n}</b><span class="cresce">{alta(DIZ[x.e]!)}{x.f.length ? `, ${lista(x.f.map((f) => faceNome(f, x.n)))}` : ''}{#if x.certeza === 'média'}<small>Não li a face. Confira.</small>{/if}</span>
        </label>
      {/each}
    </div>
    <button class="bt tinta todo" disabled={!vale.length} onclick={anota}>Anotar {plural(vale.length, 'dente', 'dentes')}</button>
  {:else}<p class="miudo" role="status">Diga o número do dente e o que ele tem.</p>{/if}
</section>

<style>
  section {
    display: grid;
    gap: 10px;
    padding: 14px;
  }
  .vivo {
    border-color: var(--ambar);
  }
  .gota {
    flex: none;
  }
  textarea {
    resize: none;
    line-height: 1.4;
  }
  .achou {
    display: grid;
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    cursor: pointer;
  }
  label + label {
    border-top: 1px solid var(--linha);
  }
  label:has(input:not(:checked)) span {
    text-decoration: line-through;
    color: var(--tinta-3);
  }
  input {
    width: 20px;
    height: 20px;
    accent-color: var(--cor);
  }
  b {
    font-size: 15px;
  }
  small {
    display: block;
    color: var(--atencao);
    font-weight: 600;
  }
</style>
