<script lang="ts">
  import { onMount } from 'svelte';
  import Topo from '../config/Topo.svelte';
  import type { Marca } from '../gestao/tipos';
  import { cnpjBonito, conserta, leLogo, suaveDe } from '../marca/logo';
  import Mesa from '../marca/Mesa.svelte';
  import Chave from '../modulos/Chave.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { copia } from '../nucleo/guarda';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Clinica } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Selo from '../pecas/Selo.svelte';

  /** Tudo que se muda aqui aparece na mesa ao lado na hora. Para a clínica, só depois de publicar. */
  let era = $state.raw<Marca | null>(null);
  let m = $state<Marca | null>(null);
  let erro = $state('');
  let ruim = $state('');
  let indo = $state(false);
  let solta = $state(false);
  let sugerida = $state<string | null>(null);
  let digitada = $state('');
  let campo = $state<HTMLInputElement>();
  const guarda = copia<Marca>('marca', () => era?.versao ?? 0);
  // Toda cor desta lista já passa no contraste, no papel e na tela.
  const CORES = ['#0F6478', '#1D5FA8', '#4B4FC4', '#7A2E8E', '#A3285F', '#B4401A', '#7A5A10', '#566218', '#1F7A4D', '#3D4650'];
  const so = (x: Marca): Omit<Marca, 'versao' | 'tirado'> => ({ nome: x.nome.trim(), subtitulo: x.subtitulo?.trim() || null, cor: x.cor.toUpperCase(), suave: x.suave.toUpperCase(), logo: x.logo, selo: x.selo, endereco: x.endereco?.trim() || null, cnpj: x.cnpj?.trim() || null, cnes: x.cnes?.trim() || null });
  const mudou = $derived(Boolean(era && m && JSON.stringify(so(era)) !== JSON.stringify(so(m))));
  const troca = $derived(m ? conserta(m.cor) : null);
  const poe = (x: Marca): void => {
    era = x;
    m = { ...x, cnpj: x.cnpj && cnpjBonito(x.cnpj) };
    era = { ...m };
    digitada = x.cor;
  };
  async function carrega(): Promise<void> {
    try {
      poe(await le<Marca>('/marca'));
      const v = guarda.antiga();
      if (v?.versao === era!.versao) {
        m = v.v;
        digitada = v.v.cor;
      } else guarda.tira();
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void carrega());
  $effect(() => {
    if (mudou) guarda.poe($state.snapshot(m)!);
    else if (era) guarda.tira();
  });
  function pinta(c: string): void {
    digitada = c;
    if (/^#[0-9a-f]{6}$/i.test(c)) {
      m!.cor = c.toUpperCase();
      m!.suave = suaveDe(c);
    }
  }
  async function pega(a: File | undefined): Promise<void> {
    if (!a) return;
    ruim = '';
    try {
      const l = await leLogo(a);
      m!.logo = l.dados;
      sugerida = l.cor && l.cor !== m!.cor ? (conserta(l.cor) ?? l.cor) : null;
      if (l.menor) avisos.mostra('A logo ficou menor para abrir rápido. Confira na mesa ao lado.');
    } catch (e) {
      ruim = e instanceof Error ? e.message : 'Não deu para abrir este arquivo.';
    }
  }
  async function manda(x: Omit<Marca, 'versao' | 'tirado'>, versao: number): Promise<Marca> {
    const n = await pede<Marca>('PUT', '/marca', { ...x, versao });
    sessao.veste({ ...sessao.clinica!, nome: n.nome, cor: n.cor, suave: n.suave, logo: n.logo } as Clinica);
    guarda.tira();
    poe(n);
    return n;
  }
  async function publica(): Promise<void> {
    indo = true;
    ruim = '';
    const antes = so(era!);
    try {
      const n = await manda(so(m!), era!.versao);
      festa.mostra('Marca no ar', 'A tela, o papel e o celular do paciente já mudaram.');
      avisos.mostra(n.tirado?.length ? `Publicada. Da logo ${plural(n.tirado.length, 'parte que não era desenho saiu', 'partes que não eram desenho saíram')}.` : 'Marca publicada.', () => void manda(antes, n.versao).then(() => avisos.mostra('Voltou a marca de antes.'), (e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      ruim = recado(e);
      if (ehErro(e, 'versao_antiga')) {
        const meu = $state.snapshot(m)!;
        await carrega();
        m = { ...meu, versao: era!.versao };
        ruim = 'Outra pessoa publicou a marca agora. O seu desenho continua aqui: confira e publique de novo.';
      }
    }
    indo = false;
  }
</script>

<div class="pagina">
  <Topo titulo="Marca da clínica" sub="A Silvea fica por trás. Quem aparece é a clínica." />
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>{/if}
  {#if m}
    <div class="duas">
      <form class="lado" onsubmit={(e) => { e.preventDefault(); void publica(); }}>
        <button type="button" class={['logo', { solta }]} onclick={() => campo?.click()} ondragover={(e) => { e.preventDefault(); solta = true; }} ondragleave={() => (solta = false)} ondrop={(e) => { e.preventDefault(); solta = false; void pega(e.dataTransfer?.files[0]); }}>
          <Selo clinica={{ ...sessao.clinica!, nome: m.nome || 'C', logo: m.logo }} t={58} /><span><b>{m.logo ? 'Trocar a logo' : 'Pôr a logo'}</b><small>Solte o arquivo aqui. SVG fica melhor no papel; PNG com fundo transparente também serve.</small></span></button>
        <input class="so-leitor" type="file" tabindex="-1" aria-hidden="true" accept=".svg,image/svg+xml,image/png,image/jpeg,image/webp" bind:this={campo} onchange={(e) => { void pega(e.currentTarget.files?.[0]); e.currentTarget.value = ''; }} />
        {#if m.logo}<button type="button" class="bt solto tira" onclick={() => { m!.logo = null; sugerida = null; }}>Ficar sem logo, só com a inicial</button>{/if}
        {#if sugerida}<div class="surge sugere"><i style:background={sugerida}></i><span class="cresce">Esta cor veio da sua logo.</span><button type="button" class="bt" onclick={() => { pinta(sugerida!); sugerida = null; }}>Usar</button></div>{/if}
        <fieldset><legend>Cor da clínica</legend>
          <div class="cores">{#each CORES as c (c)}<button type="button" aria-label="Cor {c}" aria-pressed={m.cor === c} style:--c={c} onclick={() => pinta(c)}><Icone nome="certo" t={16} /></button>{/each}</div>
          <div class="linha"><input class="roda" type="color" aria-label="Escolher outra cor" value={m.cor.toLowerCase()} oninput={(e) => pinta(e.currentTarget.value.toUpperCase())} /><input class="entrada" aria-label="Cor em número" maxlength="7" spellcheck="false" value={digitada} oninput={(e) => pinta(e.currentTarget.value.trim().replace(/^(?!#)/, '#'))} /></div>
          {#if troca}<div class="aviso surge" role="status"><p><b>Fica bonita, mas difícil de ler.</b> Em texto pequeno, muita gente não veria.</p><button type="button" class="bt" onclick={() => pinta(troca!)}><i style:background={troca}></i>Usar a irmã mais escura</button></div>{:else}<p class="miudo passa"><Icone nome="certo" t={15} />Dá para ler bem na tela e no papel.</p>{/if}
        </fieldset>
        <label class="campo"><span>Nome</span><input class="entrada" required maxlength="80" bind:value={m.nome} /></label>
        <label class="campo"><span>Linha de baixo</span><input class="entrada" maxlength="80" placeholder="Clínica integrada" bind:value={m.subtitulo} /></label>
        <fieldset><legend>No rodapé do papel</legend>
          <label class="campo"><span>Endereço</span><input class="entrada" maxlength="200" placeholder="Rua, número, bairro, cidade" bind:value={m.endereco} /></label>
          <div class="par"><label class="campo"><span>CNPJ</span><input class="entrada" maxlength="18" autocomplete="off" value={m.cnpj ?? ''} oninput={(e) => { m!.cnpj = cnpjBonito(e.currentTarget.value); e.currentTarget.value = m!.cnpj; }} /></label>
            <label class="campo"><span>CNES</span><input class="entrada" inputmode="numeric" maxlength="7" autocomplete="off" bind:value={m.cnes} /></label></div>
        </fieldset>
        <div class="linha"><Chave nome="Mostrar feito com silvea" on={m.selo} onmuda={() => (m!.selo = !m!.selo)} /><span>Mostrar "feito com silvea"<small>Na tela e no celular. No papel nunca aparece.</small></span></div>
        {#if ruim}<p class="erro" role="alert">{ruim}</p>{/if}
        {#if mudou}<div class="barra surge"><button type="button" class="bt" onclick={() => { m = { ...era! }; digitada = era!.cor; sugerida = null; ruim = ''; }}>Voltar</button><button class="bt tinta cresce" disabled={indo || Boolean(troca) || !m.nome.trim()}>Publicar para todos</button></div>{/if}
      </form>
      <div class="ver"><Mesa {m} /></div>
    </div>
  {/if}
</div>

<style>
  .duas {
    display: grid;
    grid-template-columns: 340px minmax(0, 1fr);
    gap: 40px;
    align-items: start;
  }
  .lado {
    display: grid;
    gap: 18px;
  }
  .ver {
    position: sticky;
    top: 24px;
  }
  .logo {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 16px;
    border: 1.5px dashed var(--linha-forte);
    border-radius: 18px;
    text-align: left;
    transition: border-color 160ms, background-color 160ms;
  }
  .logo:hover,
  .solta {
    border-color: var(--cor);
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .tira {
    justify-self: start;
    margin: -12px 0 -10px -12px;
    font-size: 14px;
  }
  .sugere,
  .aviso {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 8px 8px 14px;
    border-radius: 14px;
    background: var(--nevoa);
  }
  .aviso {
    flex-wrap: wrap;
    padding: 12px 14px;
    background: var(--atencao-suave);
  }
  i {
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 50%;
  }
  fieldset {
    display: grid;
    gap: 12px;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: 10px;
    padding: 0;
    font-weight: 600;
  }
  .cores {
    display: grid;
    grid-template-columns: repeat(5, 44px);
    justify-content: space-between;
    gap: 10px;
  }
  .cores button {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    background: var(--c);
    color: #fff;
    transition: transform 220ms var(--curva), box-shadow 220ms;
  }
  .cores button:hover {
    transform: scale(1.08);
  }
  .cores :global(svg) {
    opacity: 0;
  }
  .cores [aria-pressed='true'] {
    box-shadow: 0 0 0 3px #fff, 0 0 0 5px var(--c);
  }
  .cores [aria-pressed='true'] :global(svg) {
    opacity: 1;
  }
  .roda {
    width: 48px;
    height: 48px;
    flex: none;
    padding: 4px;
    border: 1px solid var(--linha-forte);
    border-radius: 12px;
    background: #fff;
    cursor: pointer;
  }
  .passa {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--feito);
  }
  .par {
    display: grid;
    grid-template-columns: 1fr 110px;
    gap: 12px;
  }
  .barra {
    position: sticky;
    bottom: 12px;
    display: flex;
    gap: 10px;
    padding: 10px;
    border: 1px solid var(--linha);
    border-radius: 18px;
    background: #fff;
    box-shadow: var(--sombra-alta);
  }
  @media (max-width: 1100px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
      gap: 26px;
    }
    .ver {
      position: static;
      order: -1;
    }
    .lado {
      max-width: 520px;
    }
    .barra {
      bottom: 82px;
    }
  }
</style>
