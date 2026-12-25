<script lang="ts">
  import { onMount } from 'svelte';
  import { Cena } from '../corpo/cena';
  import { lugar, regiaoEm, type Ponto } from '../corpo/dados';
  import { encosta, type Malha } from '../corpo/malha';

  /** O corpo no celular: tocar onde dói e dizer quanto. O ponto aparece na consulta de quem atende. */
  interface Marca { regiao: string; lado: string | null; forca: number; ponto: Ponto }
  const { onmarca, onfecha }: { onmarca: (m: Marca) => boolean; onfecha: () => void } = $props();
  let casa = $state<HTMLDivElement>();
  let cena: Cena | null = null;
  let pele: Malha | null = null;
  let sem = $state(false);
  let pronto = $state(false);
  let ponto = $state.raw<Ponto | null>(null);
  let forca = $state(5);
  let foi = $state('');
  let erro = $state('');
  const nome = $derived(ponto ? lugar(...ponto) : '');
  onMount(() => {
    const c = (cena = new Cena({
      toque: (p) => {
        ponto = pele ? encosta(pele, p) : p;
        foi = '';
        c.marcas([{ id: 'eu', p: ponto, forca }]);
        c.mira('eu', ponto);
        navigator.vibrate?.(15);
      },
      orgao: () => {},
      sobre: () => {},
      quadro: () => {},
    }));
    c.tela.setAttribute('aria-label', 'Corpo em 3D. Arraste para girar e toque onde dói.');
    if (!c.serve) return void (sem = true);
    c.poeEm(casa!);
    c.liga((m) => {
      pele = m;
      pronto = true;
      return [];
    }).catch(() => (sem = true));
    return () => c.solta();
  });
  $effect(() => {
    if (ponto) cena?.marcas([{ id: 'eu', p: ponto, forca }]);
  });
  function manda(): void {
    if (!ponto) return;
    const p = ponto.map((v) => Math.round(v * 1e4) / 1e4) as Ponto;
    if (!onmarca({ ...regiaoEm(p), forca, ponto: p })) return void (erro = 'A conexão caiu. Espere voltar e mande de novo.');
    erro = '';
    foi = nome;
    ponto = null;
    cena?.inteiro();
    navigator.vibrate?.([20, 40, 20]);
  }
</script>

<div class="linha larga"><h2>{ponto ? `Dói aqui: ${nome}?` : foi ? 'Foi. Dói em mais algum lugar?' : 'Toque onde dói.'}</h2><button class="bt link" onclick={onfecha}>Pronto</button></div>
{#if sem}<p>Este celular não abriu o corpo. Conte com palavras onde dói.</p>{:else}
  <div class="palco" bind:this={casa}>{#if !pronto}<p class="apoio">Montando o corpo</p>{/if}</div>
  {#if ponto}
    <div class="sobe quanto"><p id="t-forca"><b>Quanto dói?</b> {forca} de 10</p><input type="range" min="0" max="10" step="1" aria-labelledby="t-forca" bind:value={forca} style:--v="{forca * 10}%" /></div>
    <button class="bt tinta todo" onclick={manda}>Mandar este ponto</button>
  {:else}<div class="linha vistas"><button class="bt" onclick={() => cena?.vira(0)}>Frente</button><button class="bt" onclick={() => cena?.vira(Math.PI)}>Costas</button></div>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <p class="credito">Modelo: <a href="https://lifesciencedb.jp/bp3d/" target="_blank" rel="noreferrer">BodyParts3D</a>, © DBCLS, <a href="https://creativecommons.org/licenses/by-sa/2.1/jp/deed.pt" target="_blank" rel="noreferrer">CC BY-SA 2.1 JP</a></p>
{/if}

<style>
  .palco {
    display: grid;
    grid-template: 100% / 100%;
    place-items: center;
    overflow: hidden;
    height: min(430px, 46dvh);
    background: radial-gradient(closest-side, var(--nevoa), #fff);
  }
  .vistas {
    justify-content: center;
  }
  h2 {
    text-wrap: balance;
  }
  input {
    width: 100%;
    height: 48px;
    margin: 0;
    accent-color: var(--cor);
  }
  .credito {
    font-size: 11.5px;
    color: var(--tinta-3);
  }
</style>
