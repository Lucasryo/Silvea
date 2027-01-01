<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { busca as q, le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { envia, paraVer, pega } from '../../nucleo/envio';
  import { reduz } from '../../pacientes/reduz';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../../nucleo/tempo';
  import { plural, primeiro } from '../../nucleo/texto';
  import type { Dia, Id } from '../../nucleo/tipos';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import type { Anexo } from '../../pacientes/exames';
  import Camera from './Camera.svelte';
  import Divisa from './Divisa.svelte';
  import { diaDoArquivo, dizCada, entre, par, sugestoes, type Foto, type Serie } from './regra';

  /** As fotos da mesma parte do corpo, uma contra a outra. Arrastar a divisa mostra o que mudou. */
  interface Props { paciente: Id; nome: string; atendimento: Id | null; leitura: boolean; onmudou?: () => void }
  const { paciente, nome, atendimento, leitura, onmudou = () => {} }: Props = $props();
  let l = $state.raw<Serie[] | null>(null);
  let erro = $state('');
  let qual = $state('');
  let quer = $state<{ antes: number; depois: number } | null>(null);
  let novo = $state.raw<Origem | null>(null);
  let nomeNovo = $state('');
  let camera = $state.raw<{ serie: string; antes: string | null; razao: number } | null>(null);
  let andou = $state<number | null>(null);
  let falhou = $state.raw<{ motivo: string; denovo: () => void } | null>(null);
  let campo: HTMLInputElement;
  let paraSerie = '';
  const edita = $derived(!leitura && sessao.pode('EditarProntuario'));
  const s = $derived(l?.find((x) => x.serie === qual) ?? l?.[0]);
  const v = $derived.by(() => {
    const p = quer ?? par(s), n = s?.fotos.length ?? 0;
    return { antes: s?.fotos[Math.min(p.antes, n - 1)], depois: s?.fotos[Math.min(p.depois, n - 1)] };
  });
  const busca = (): Promise<void> => le<{ itens: Serie[] }>(`/pacientes/${paciente}/fotos/series`).then((r) => { l = r.itens; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => {
    void busca();
    return vigia(['anexo'], () => void busca());
  });

  /** Cada foto desce uma vez só, e some da memória ao sair. */
  interface Vista { url: string; razao: number }
  let vistas = $state.raw<Record<Id, Vista | null>>({});
  const indo = new Set<Id>();
  let morta = false;
  const corta = new AbortController();
  async function traz(f: Foto): Promise<void> {
    if (indo.has(f.anexo_id)) return;
    indo.add(f.anexo_id);
    try {
      const { blob } = await pega(`/anexos/${f.anexo_id}/arquivo`, undefined, {}, corta.signal);
      const u = await paraVer(blob);
      if (!u || u.tipo !== 'imagem') throw new Error('nao é foto');
      const i = new Image();
      i.src = u.url;
      await i.decode();
      if (morta) return URL.revokeObjectURL(u.url);
      vistas = { ...vistas, [f.anexo_id]: { url: u.url, razao: i.naturalWidth / i.naturalHeight } };
    } catch {
      indo.delete(f.anexo_id);
      vistas = { ...vistas, [f.anexo_id]: null };
    }
  }
  $effect(() => {
    for (const f of [v.antes, v.depois, s?.fotos.at(-1)]) if (f && !(f.anexo_id in vistas)) void traz(f);
  });
  onDestroy(() => {
    morta = true;
    corta.abort();
    larga();
    Object.values(vistas).forEach((x) => x && URL.revokeObjectURL(x.url));
  });
  const a = $derived(v.antes ? vistas[v.antes.anexo_id] : undefined);
  const b = $derived(v.depois ? vistas[v.depois.anexo_id] : undefined);

  function abre(serie: string): void {
    const u = l?.find((x) => x.serie === serie)?.fotos.at(-1);
    const f = u && vistas[u.anexo_id];
    novo = null;
    avisos.fecha();
    camera = { serie, antes: f?.url ?? null, razao: f?.razao ?? 3 / 4 };
  }
  function doAparelho(serie: string): void {
    paraSerie = serie;
    camera = null;
    novo = null;
    campo.click();
  }
  const volta = (x: Anexo) => async (): Promise<void> => {
    try {
      await pede('POST', `/anexos/${x.id}/excluir`, { versao: x.versao, motivo: 'Desfeito logo depois da foto' });
      await busca();
      onmudou();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  };
  async function manda(serie: string, arquivo: Blob, feito_em: string, id = uuid7()): Promise<void> {
    camera = null;
    falhou = null;
    andou = 0;
    try {
      const x = await envia<Anexo>(`/pacientes/${paciente}/anexos/enviar${q({ tipo: 'foto', titulo: serie, feito_em, id, serie, atendimento_id: atendimento })}`, arquivo instanceof File ? await reduz(arquivo) : arquivo, (p) => (andou = p));
      qual = serie;
      quer = null;
      await busca();
      qual = l?.find((y) => y.fotos.some((f) => f.anexo_id === id))?.serie ?? serie;
      avisos.mostra(`Foto guardada em ${primeiro(nome)}`, () => void volta(x)());
      onmudou();
    } catch (e) {
      // A foto continua na memória: tentar de novo manda a mesma, com o mesmo id.
      falhou = { motivo: recado(e), denovo: () => void manda(serie, arquivo, feito_em, id) };
    }
    andou = null;
  }
  function escolheu(): void {
    const f = campo.files?.[0];
    campo.value = '';
    if (!f) return;
    if (!/\.(jpe?g|png|webp)$/i.test(f.name) && !/^image\/(jpeg|png|webp)$/.test(f.type)) return void (falhou = { motivo: 'Só entra foto em JPG, PNG ou WebP.', denovo: () => campo.click() });
    confere = { serie: paraSerie, arquivo: f, url: URL.createObjectURL(f) };
    dia = diaDoArquivo(f.name, partes(f.lastModified, sessao.fuso).dia, sessao.hoje);
  }
  /** Foto que veio do aparelho: a data manda na comparação, então a pessoa confere. */
  let confere = $state.raw<{ serie: string; arquivo: File; url: string } | null>(null);
  let dia = $state<Dia>('');
  function larga(): void {
    if (confere) URL.revokeObjectURL(confere.url);
    confere = null;
  }
  const datas = $derived(dizCada(s?.fotos ?? [], diaCheio));
  const rotulo = (f: Foto): string => datas[s!.fotos.indexOf(f)] ?? diaCheio(f.feito_em);
</script>

<input bind:this={campo} type="file" accept="image/jpeg,image/png,image/webp" hidden onchange={escolheu} />

{#snippet canto(lado: 'antes' | 'depois')}
  <select class={['canto', lado]} aria-label={lado === 'antes' ? 'Foto da esquerda' : 'Foto da direita'} value={String(s!.fotos.indexOf(v[lado]!))} onchange={(e) => (quer = { ...(quer ?? par(s)), [lado]: Number(e.currentTarget.value) })}>
    {#each s!.fotos as f, i (f.anexo_id)}<option value={String(i)}>{rotulo(f)}</option>{/each}
  </select>
{/snippet}

{#if erro && !l}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else if !l}<Osso n={5} alto={56} />
{:else}
  <div class="linha larga quebra alto">
    {#if l.length}<div class="linha quebra" role="group" aria-label="Séries de fotos">{#each l as x (x.serie)}<button class="pilula" aria-pressed={x === s} onclick={() => { qual = x.serie; quer = null; }}>{x.serie}<small>{x.fotos.length}</small></button>{/each}</div>{:else}<h2>Fotos de {primeiro(nome)}</h2>{/if}
    {#if edita}<div class="linha">{#if s}<button class="bt solto" onclick={(e) => { nomeNovo = ''; novo = origemDe(e); }}>Nova série</button><button class="bt tinta" disabled={andou !== null} onclick={() => abre(s!.serie)}>Fotografar de novo</button>{:else}<button class="bt tinta" onclick={(e) => { nomeNovo = ''; novo = origemDe(e); }}>Primeira foto</button>{/if}</div>{/if}
  </div>
  {#if andou !== null}<p class="sobe-foto" role="status"><span style:transform="scaleX({andou})"></span>Guardando a foto</p>{/if}
  {#if falhou}<p class="erro" role="alert">{falhou.motivo} <button class="bt link" onclick={falhou.denovo}>Tentar de novo</button></p>{/if}
  {#if !s}<div class="vazia"><p>Guarde a mesma parte do corpo de tempos em tempos. Na segunda foto, a anterior aparece transparente por cima da câmera, para acertar o ângulo.</p></div>
  {:else if a === null || b === null}<p class="erro" role="alert">Uma das fotos não abriu. <button class="bt link" onclick={() => (vistas = Object.fromEntries(Object.entries(vistas).filter(([, x]) => x)))}>Tentar de novo</button></p>
  {:else if !a || !b}<div class="espera"><Osso n={1} alto={360} /></div>
  {:else if s.fotos.length === 1}
    <figure><img src={a.url} alt="{s.serie}, {rotulo(v.antes!)}" /><figcaption>{rotulo(v.antes!)}. Com a próxima, dá para comparar.</figcaption></figure>
  {:else}
    {#key s.serie}<Divisa antes={a.url} depois={b.url} razao={b.razao} dizAntes="{s.serie}, {rotulo(v.antes!)}" dizDepois="{s.serie}, {rotulo(v.depois!)}">{#snippet cantos()}{@render canto('antes')}{@render canto('depois')}{/snippet}</Divisa>{/key}
    <p class="diz">{plural(s.fotos.length, 'foto', 'fotos')}, {entre(v.antes!.feito_em, v.depois!.feito_em)}. Toque na data para trocar.</p>
  {/if}
{/if}

{#if novo}<Pop capa="fotos" titulo="Nova série" sub="O nome diz a parte do corpo e o lado." de={novo} largura={400} onfecha={() => (novo = null)}>
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); if (nomeNovo.trim().length > 1) abre(nomeNovo.trim()); }}>
      <div class="linha quebra">{#each sugestoes(sessao.areas, l ?? []) as n (n)}<button type="button" class="pilula" aria-pressed={nomeNovo === n} onclick={() => (nomeNovo = n)}>{n}</button>{/each}</div>
      <label class="campo"><span>Nome</span><input class="entrada" bind:value={nomeNovo} maxlength="60" autocomplete="off" /></label>
      <div class="linha"><button type="button" class="bt cresce" disabled={nomeNovo.trim().length < 2} onclick={() => doAparelho(nomeNovo.trim())}>Escolher arquivo</button><button class="bt tinta cresce" disabled={nomeNovo.trim().length < 2}>Abrir a câmera</button></div>
    </form></Pop>{/if}
{#if confere}{const x = $derived(confere)}<Pop titulo={x.serie} sub="Confira o dia: é ele que põe a foto no lugar certo." de={{ x: innerWidth / 2, y: innerHeight / 2, w: 0, h: 0 }} tipo="centro" largura={380} onfecha={larga}>
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); const a = x.arquivo, n = x.serie; larga(); void manda(n, a, dia); }}><img class="mostra" src={x.url} alt="A foto escolhida" /><label class="campo"><span>Tirada em</span><input class="entrada" type="date" max={sessao.hoje} required bind:value={dia} /></label><button class="bt tinta todo" disabled={!dia}>Guardar</button></form></Pop>{/if}
{#if camera}{const c = $derived(camera)}<Camera serie={c.serie} antes={c.antes} razao={c.razao} onfecha={() => (camera = null)} onfoto={(x) => manda(c.serie, x, sessao.hoje)} onarquivo={() => doAparelho(c.serie)} />{/if}

<style>
  .alto {
    margin-bottom: 14px;
  }
  .pilula small {
    margin-left: 7px;
    color: var(--tinta-2);
  }
  .canto {
    position: absolute;
    top: 10px;
    min-height: var(--alvo);
    padding: 0 10px;
    border: 0;
    border-radius: var(--r-p);
    background: color-mix(in srgb, var(--papel) 94%, transparent);
    box-shadow: var(--sombra-p);
    color: var(--tinta);
    font-weight: 600;
    cursor: pointer;
  }
  .antes {
    left: 10px;
  }
  .depois {
    right: 10px;
  }
  .diz,
  figcaption {
    margin-top: 10px;
    color: var(--tinta-2);
    text-align: center;
  }
  figure img {
    display: block;
    max-width: 100%;
    max-height: min(68dvh, 680px);
    margin-inline: auto;
    border-radius: var(--r-g);
  }
  .mostra {
    max-height: 44dvh;
    margin-inline: auto;
    border-radius: var(--r);
  }
  .espera {
    max-width: 480px;
    margin-inline: auto;
  }
  .sobe-foto {
    position: relative;
    margin-bottom: 12px;
    padding: 10px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    overflow: hidden;
  }
  .sobe-foto span {
    position: absolute;
    inset: auto 0 0;
    height: 3px;
    background: var(--cor);
    transform-origin: 0;
  }
  .vazia {
    padding: 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
</style>
