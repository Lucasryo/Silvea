<script lang="ts">
  import { lista, plural } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import type { FaceDente } from '../nucleo/tipos';
  import { alta, DIZ, faceNome, FACES } from './dados';
  import { entende, junta, sobra, type Achado } from './ditado';
  import type { Arcada } from './estado.svelte';

  /** O exame em frase vira dente marcado, depois que a pessoa confere. A leitura é por regras e não sai do aparelho. */
  interface Props { a: Arcada; onle: (l: Achado[]) => void }
  const { a, onle }: Props = $props();
  let texto = $state('');
  let fora = $state<string[]>([]);
  /** A face que a pessoa disse no toque, quando a frase não disse. */
  let faces = $state<Record<string, FaceDente[]>>({});
  /** O que não deu para ler só aparece quando a pessoa para de escrever: número pela metade não é erro. */
  let parado = $state(false);
  const leitura = $derived(entende(texto));
  const achou = $derived(leitura.achados.map((x) => (x.falta && faces[x.id]?.length ? { ...x, f: faces[x.id]!, falta: false } : x)));
  const vale = $derived(achou.filter((x) => !fora.includes(x.id)));
  const semFace = $derived([...new Set(vale.filter((x) => x.falta).map((x) => String(x.n)))]);
  const dentes = $derived(new Set(vale.map((x) => x.n)).size);
  $effect(() => {
    void texto;
    parado = false;
    const t = setTimeout(() => (parado = true), 700);
    return () => clearTimeout(t);
  });
  const poe = (id: string, f: FaceDente): void => void (faces = { ...faces, [id]: faces[id]?.includes(f) ? faces[id].filter((q) => q !== f) : [...(faces[id] ?? []), f] });
  $effect(() => onle(vale));
  function anota(): void {
    if (!vale.length || semFace.length) return;
    const l = vale, n = dentes, resto = sobra(leitura);
    texto = resto;
    fora = [];
    faces = {};
    a.anota(junta(a.dentes, l), `${plural(n, 'dente anotado', 'dentes anotados')}.${resto ? ' O que não entrou continua escrito.' : ''}`);
  }
</script>

<section class={['cartao', { vivo: texto }]}>
  <div class="linha">
    <span class="gota"><Gota t={26} /></span>
    <textarea class="entrada" rows={texto ? 3 : 1} aria-label="Escreva ou dite o exame" placeholder="Escreva ou dite o exame" bind:value={texto} onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey && vale.length) { e.preventDefault(); anota(); } else if (e.key === 'Escape') { texto = ''; } }}></textarea>
  </div>
  {#if !texto}<p class="miudo">Assim: 46 cárie oclusal e distal, 36 ausente. Para ditar, use o microfone do teclado.</p>
  {:else}{#if achou.length}
    <div class="achou" role="group" aria-label="O que a Silvea leu">
      {#each achou as x, i (x.id)}
        <label class="sobe" style:--i={i}>
          <input type="checkbox" checked={!fora.includes(x.id)} onchange={() => (fora = fora.includes(x.id) ? fora.filter((q) => q !== x.id) : [...fora, x.id])} />
          <b>{x.n}</b><span class="cresce">{alta(DIZ[x.e]!)}{x.f.length ? `, ${lista(x.f.map((f) => faceNome(f, x.n)))}` : ''}</span>
        </label>
        {#if leitura.achados[i]?.falta && !fora.includes(x.id)}
          <div class="faces" role="group" aria-label="Face do {x.n}"><small>{x.falta ? 'Em qual face?' : 'Face'}</small>{#each FACES as f (f)}<button type="button" class="pilula" aria-pressed={x.f.includes(f)} onclick={() => poe(x.id, f)}>{alta(faceNome(f, x.n))}</button>{/each}</div>
        {/if}
      {/each}
    </div>
    {/if}
    {#if parado && leitura.naoLidos.length}
      <div class="nao" role="status"><b>Não entrou</b>{#each leitura.naoLidos as x, i (i)}<p>"{x.texto}"<small>{x.porque}</small></p>{/each}</div>
    {/if}
    {#if achou.length}<button class="bt tinta todo" disabled={!vale.length || Boolean(semFace.length)} onclick={anota}>{semFace.length ? `Falta a face do ${lista(semFace)}` : `Anotar ${plural(dentes, 'dente', 'dentes')}`}</button>
    {:else if !leitura.naoLidos.length || !parado}<p class="miudo" role="status">Diga o número do dente e o que ele tem.</p>{/if}
  {/if}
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
  .faces {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    padding: 0 0 10px 30px;
  }
  .faces small {
    width: 100%;
  }
  .nao {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .nao b {
    font-size: 13px;
  }
  .nao small {
    font-weight: 500;
  }
</style>
