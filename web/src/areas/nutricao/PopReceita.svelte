<script module lang="ts">
  /** A receita nova que se fechou sem guardar. Esc no lugar errado não joga fora meia hora de escrita. */
  let meia: { nome: string; porcoes: string; pronto: string; minutos: string; preparo: string; alergenos: string[]; outro: string; ing: unknown[] } | null = null;
</script>

<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { sessao } from '../../nucleo/sessao.svelte';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pop from '../../pecas/Pop.svelte';
  import { escreve, leNumero } from '../numero';
  import AchaComida from './AchaComida.svelte';
  import { aprende, despensa, esquece, medidas, procura } from './mesa.svelte';
  import { comMedida, comQuanto, emGramas, escreveQuanto, GRAMAS, leQuanto, MACROS, medidaNo, porcaoDe, quantoDe, soma } from './regra';
  import PopMedida from './PopMedida.svelte';
  import type { Alimento, Cozinha, Porcao } from './tipos';

  /** A receita de cozinha: ingredientes na mesma mesa do plano, e o que cada porção leva andando ao lado. */
  interface Props { id: string | null; nome?: string; de: Origem; onfecha: () => void; onpronto?: (a: Alimento | null) => void }
  const { id, nome: comeco = '', de, onfecha, onpronto }: Props = $props();
  const novo = uuid7();
  let r = $state.raw<Cozinha | null>(null);
  // svelte-ignore state_referenced_locally
  let nome = $state(comeco);
  let porcoes = $state('4');
  let pronto = $state('');
  let minutos = $state('');
  let preparo = $state('');
  let alergenos = $state<string[]>([]);
  let outro = $state('');
  let ing = $state.raw<(Porcao & { k: string })[]>([]);
  let meio = $state<Record<string, string>>({});
  let erro = $state('');
  let indo = $state(false);
  let nova = $state.raw<{ i: Porcao & { k: string }; de: Origem } | null>(null);
  // svelte-ignore state_referenced_locally
  let lendo = $state(Boolean(id));
  // svelte-ignore state_referenced_locally
  let edita = $state(!id);
  let mexeu = $state(false);
  const pode = sessao.pode('EditarProntuario');
  const COSTUMA = ['Leite', 'Ovo', 'Trigo', 'Soja', 'Amendoim', 'Castanhas', 'Peixe', 'Camarão'];
  let voltou = $state(false);
  let guardou = false;
  function deVolta(): void {
    if (!meia) return;
    ({ nome, porcoes, pronto, minutos, preparo, alergenos, outro } = meia);
    ing = meia.ing as typeof ing;
    voltou = mexeu = true;
    meia = null;
  }
  onDestroy(() => {
    if (!id && mexeu && !guardou && (ing.length || preparo.trim())) meia = $state.snapshot({ nome, porcoes, pronto, minutos, preparo, alergenos, outro, ing });
  });
  let tinha = $state(!untrack(() => id) && Boolean(meia));
  onMount(() => {
    if (!id) return;
    le<Cozinha>(`/receitas-de-cozinha/${id}`).then(async (x) => {
      r = x;
      nome = x.nome;
      porcoes = escreve(x.rende.porcoes);
      pronto = escreve(x.rende.gramas, 0).replace(/\./g, '');
      minutos = String(x.minutos ?? '');
      preparo = x.preparo ?? '';
      alergenos = x.alergenos;
      ing = x.ingredientes.map((i) => ({ ...i, k: uuid7() }));
      lendo = false;
      for (const i of x.ingredientes) if (!despensa.has(i.alimento_id)) await procura(i.nome).catch(() => {});
    }, (e: unknown) => ((erro = recado(e)), (lendo = false)));
  });
  const n = $derived(leQuanto(porcoes));
  const c = $derived(soma(ing, (q) => despensa.get(q)));
  const cru = $derived(ing.reduce((t, i) => t + i.gramas, 0));
  const pesoPronto = $derived(leNumero(pronto));
  const cada = $derived(n ? (pesoPronto || cru) / n : 0);
  const por = (k: string): string => (n && c.v[k] !== undefined ? escreve(c.v[k]! / n, 0) : '');
  async function entra(a: Alimento): Promise<void> {
    const i = { ...porcaoDe(a), k: uuid7() };
    ing = [...ing, i];
    mexeu = true;
    await tick();
    const x = document.querySelector<HTMLInputElement>(`[data-i="${i.k}"]`);
    x?.focus();
    x?.select();
  }
  const muda = (k: string, f: (i: Porcao & { k: string }) => Porcao & { k: string }): void => void ((mexeu = true), (ing = ing.map((i) => (i.k === k ? f(i) : i))));
  async function guarda(fecha: () => void): Promise<void> {
    if (!nome.trim()) return void (erro = 'Dê um nome à receita.');
    if (!n) return void (erro = 'Diga quantas porções rende.');
    if (!ing.length) return void (erro = 'Ponha ao menos um ingrediente.');
    const min = leNumero(minutos);
    if (Number.isNaN(min) || Number.isNaN(pesoPronto)) return void (erro = 'Peso e minutos são só número.');
    indo = true;
    erro = '';
    try {
      const corpo = { nome: nome.trim(), rende: { porcoes: n, gramas: pesoPronto || null }, ingredientes: ing.map(({ alimento_id, nome: q, gramas, medida, quantidade }) => ({ alimento_id, nome: q, gramas, medida, quantidade })), preparo: preparo.trim(), minutos: min === null ? null : Math.round(min), alergenos: [...alergenos, ...(outro.trim() ? [outro.trim()] : [])] };
      const x = r ? await pede<Cozinha>('PUT', `/receitas-de-cozinha/${r.id}`, { versao: r.versao, ...corpo }) : await pede<Cozinha>('POST', '/receitas-de-cozinha', { id: novo, ...corpo }, { repete: true });
      guardou = true;
      esquece();
      // Volta da busca como alimento, com os números que o servidor calculou.
      const a = (await procura(x.nome).catch(() => [])).find((q) => q.id === x.id) ?? null;
      avisos.mostra(r ? 'Receita guardada. Os rascunhos já contam com ela' : `${x.nome} está nas receitas da clínica`);
      fecha();
      onpronto?.(a);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="prato" titulo={id ? nome || 'Receita' : 'Nova receita'} sub={id && !edita ? 'Receita da clínica' : 'Fica para todos os planos da clínica.'} {de} tipo="gaveta" largura={720} {onfecha}>
  {#snippet children(fecha)}
    {#if lendo}<Osso n={6} alto={40} />
    {:else}
      <div class="folha">
        <div class="esq">
          {#if tinha && !voltou}<p class="meia"><span class="cresce">Você fechou uma receita sem guardar.</span><button class="bt" onclick={() => { deVolta(); tinha = false; }}>Continuar ela</button></p>{/if}
          {#if edita}
            <div class="tres"><label class="campo largo"><span>Nome</span><input class="entrada" bind:value={nome} maxlength="120" autocomplete="off" data-foco={!nome || undefined} oninput={() => (mexeu = true)} /></label>
              <label class="campo"><span>Rende, em porções</span><input class="entrada" inputmode="decimal" bind:value={porcoes} oninput={() => (mexeu = true)} /></label>
              <label class="campo"><span>Peso pronto, g</span><input class="entrada" inputmode="decimal" bind:value={pronto} placeholder="se pesou" oninput={() => (mexeu = true)} /></label>
              <label class="campo"><span>Minutos</span><input class="entrada" inputmode="numeric" bind:value={minutos} oninput={() => (mexeu = true)} /></label></div>
          {:else}<p class="apoio">Rende {escreveQuanto(n ?? 1)} {medidaNo(n ?? 1, 'porção')}{minutos ? `, ${minutos} minutos` : ''}{alergenos.length ? `. Tem ${alergenos.join(', ').toLowerCase()}` : ''}.</p>{/if}
          <h3>Ingredientes</h3>
          <ul>
            {#each ing as i (i.k)}{const a = $derived(despensa.get(i.alimento_id))}
              <li><span class="nome">{i.nome}</span>
                {#if edita}<input data-i={i.k} aria-label="Quanto de {i.nome}" inputmode="decimal" autocomplete="off" value={meio[i.k] ?? (i.medida ? escreveQuanto(i.quantidade ?? 1) : escreve(i.gramas, 0))} oninput={(e) => { meio[i.k] = e.currentTarget.value; const q = leQuanto(e.currentTarget.value); if (q) muda(i.k, (x) => comQuanto(x, a, q)); }} onblur={() => delete meio[i.k]} onfocus={(e) => e.currentTarget.select()} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); document.querySelector<HTMLElement>('[data-acha="receita"]')?.focus(); } }} />
                  <select aria-label="Medida de {i.nome}" value={i.medida ?? GRAMAS} onchange={(e) => { const v = e.currentTarget.value; if (v === 'nova') { e.currentTarget.value = i.medida ?? GRAMAS; nova = { i, de: origemDe(e) }; } else muda(i.k, (x) => comMedida(x, a, v)); }}>{#each medidas(i) as x (x.nome)}<option value={x.nome}>{medidaNo(i.medida === x.nome ? (i.quantidade ?? 1) : 1, x.nome)}</option>{/each}<option value={GRAMAS}>gramas</option><option value="nova">Outra medida</option></select>
                  <button class="bt so solto" aria-label="Tirar {i.nome}" title="Tirar" onclick={() => { mexeu = true; ing = ing.filter((x) => x.k !== i.k); }}><Icone nome="x" /></button>
                {:else}<b>{quantoDe(i)}{#if i.medida}<small>{emGramas(i.gramas)}</small>{/if}</b>{/if}</li>{/each}
          </ul>
          {#if edita}<AchaComida nome="Pôr ingrediente" marca="receita" dica="Pôr ingrediente" semReceita onescolhe={entra} />{/if}
          <h3>Preparo</h3>
          {#if edita}<textarea data-guardado class="entrada" aria-label="Preparo" rows="7" bind:value={preparo} maxlength="8000" placeholder="Um passo por linha. É assim que a pessoa lê no celular." oninput={() => (mexeu = true)}></textarea>
            <h3>Tem na receita</h3>
            <div class="linha quebra" role="group" aria-label="Alérgenos">{#each [...new Set([...COSTUMA, ...alergenos])] as x (x)}{const sim = $derived(alergenos.some((q) => q.toLowerCase() === x.toLowerCase()))}<button class="pilula" aria-pressed={sim} onclick={() => { mexeu = true; alergenos = sim ? alergenos.filter((q) => q.toLowerCase() !== x.toLowerCase()) : [...alergenos, x]; }}>{x}</button>{/each}<input class="entrada outro" bind:value={outro} placeholder="Outro" maxlength="40" aria-label="Outro alérgeno" oninput={() => (mexeu = true)} /></div>
            <p class="miudo">Se bater com uma alergia da ficha, o plano avisa ao lado da comida.</p>
          {:else}<ol>{#each preparo.split('\n').filter((x) => x.trim()) as x, j (j)}<li>{x}</li>{:else}<p class="apoio">Sem preparo escrito.</p>{/each}</ol>{/if}
        </div>
        <aside>
          <div class="bandeja"><header>Cada porção leva</header><div class="miolo">
            <p class="valor">{por('kcal') || '0'}<small>kcal</small></p>
            <dl>{#each MACROS as [k, t] (k)}<div><dt>{t}</dt><dd>{por(k) ? `${por(k)} g` : 'sem dado'}</dd></div>{/each}<div><dt>Fibra</dt><dd>{por('fibra') ? `${por('fibra')} g` : 'sem dado'}</dd></div><div><dt>Sódio</dt><dd>{por('sodio') ? `${por('sodio')} mg` : 'sem dado'}</dd></div></dl>
          </div></div>
          {#if cada}<p class="miudo">A porção pesa {emGramas(cada)}, {pesoPronto ? 'pelo peso pronto' : 'pela conta do que entrou. O cozimento muda o peso: quem pesar a panela pronta acerta a porção'}.</p>{/if}
          {#if c.sem['kcal']?.length || c.sem['sodio']?.length}<p class="miudo">A fonte não mediu {[c.sem['kcal']?.length && 'caloria', c.sem['sodio']?.length && 'sódio'].filter(Boolean).join(' e ')} de algum ingrediente.</p>{/if}
          {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
          {#if edita}<button class="bt tinta todo" disabled={indo || (Boolean(r) && !mexeu)} onclick={() => guarda(fecha)}>{r ? 'Guardar a receita' : onpronto ? 'Guardar e pôr na refeição' : 'Guardar a receita'}</button>
          {:else if pode}<button class="bt todo" onclick={() => (edita = true)}>Mudar a receita</button>{/if}
        </aside>
      </div>
    {/if}
  {/snippet}
</Pop>
{#if nova}{const q = $derived(nova)}<PopMedida alimento={q.i.nome} tem={medidas(q.i)} de={q.de} onfecha={() => (nova = null)} onpronto={(x, n) => { aprende(q.i.alimento_id, x); muda(q.i.k, (y) => comQuanto({ ...y, medida: x.nome }, despensa.get(y.alimento_id), n)); }} />{/if}

<style>
  .folha {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 208px;
    gap: 22px;
    align-items: start;
  }
  aside {
    position: sticky;
    top: 0;
    display: grid;
    gap: 10px;
  }
  .valor small {
    margin-left: 5px;
  }
  .meia {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .tres {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .largo {
    grid-column: 1 / -1;
  }
  h3 {
    margin: 18px 0 4px;
    font-size: 13px;
  }
  ul li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 40px;
    border-top: 1px solid var(--linha);
  }
  .nome {
    flex: 1;
    min-width: 0;
  }
  li input,
  li select {
    height: var(--alvo);
    padding: 0 8px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    background: var(--papel);
  }
  li input {
    width: 58px;
    font-weight: 600;
    text-align: right;
  }
  li select {
    width: 138px;
    border-color: transparent;
  }
  li b {
    font-weight: 600;
  }
  li small {
    margin-left: 8px;
    color: var(--tinta-3);
    font-weight: 400;
  }
  ol {
    display: grid;
    gap: 8px;
    padding-left: 20px;
    list-style: decimal;
    line-height: 1.55;
  }
  .quebra {
    gap: 6px;
  }
  .outro {
    width: 110px;
    min-height: var(--alvo);
  }
  dl {
    margin-top: 8px;
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    padding: 4px 0;
    border-top: 1px solid var(--linha);
    font-size: 13px;
  }
  dt {
    color: var(--tinta-2);
  }
  @media (max-width: 760px) {
    .folha {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
    }
    li input,
    li select {
      height: 44px;
      font-size: 16px;
    }
    li select {
      width: 112px;
    }
  }
</style>
