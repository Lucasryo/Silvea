<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { partes } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import BannerEmMiniatura from './BannerEmMiniatura.svelte';
  import { estado, LUGAR, quanto, type Banner, type Cupom } from './cupons';
  import { FUSO } from './dados';

  /** Escreve o anúncio com ele à vista. Com cupom, o preço do site muda junto, e sai do ar sozinho quando o cupom acaba. */
  const { b, cupons, de, onfecha, onmudou, onvelho }: { b: Banner; cupons: Cupom[]; de: Origem; onfecha: () => void; onmudou: (b: Banner) => void; onvelho: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let v = $state({ titulo: b.titulo, texto: b.texto ?? '', botao: b.botao, cupom_id: b.cupom_id ?? '', de: b.de, ate: b.ate });
  let erro = $state('');
  let indo = $state(false);
  const hoje = partes(Date.now(), FUSO).dia;
  const servem = $derived(cupons.filter((c) => c.estado === 'vale' || c.id === b.cupom_id));
  const cupom = $derived(cupons.find((c) => c.id === v.cupom_id));
  async function guarda(ligado: boolean, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    const manda = (x: typeof v, liga: boolean, versao: number): Promise<Banner> => pede<Banner>('PUT', `/plataforma/banners/${b.lugar}`, { versao, ligado: liga, ...x, texto: x.texto.trim() || null, cupom_id: x.cupom_id || null }, { repete: false });
    try {
      const antes = { titulo: b.titulo, texto: b.texto ?? '', botao: b.botao, cupom_id: b.cupom_id ?? '', de: b.de, ate: b.ate };
      const era = b.ligado;
      const n = await manda($state.snapshot(v), ligado, b.versao);
      onmudou(n);
      avisos.mostra(n.estado === 'no_ar' ? 'No ar. O site mostra em até um minuto.' : ligado ? 'Guardado.' : 'Saiu do site.', () => void manda(antes, era, n.versao).then(onmudou, (e) => avisos.ruim(recado(e))));
      fecha();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga')) onvelho();
    }
    indo = false;
  }
  const dia = (nome: string, k: 'de' | 'ate'): { nome: string; k: 'de' | 'ate' } => ({ nome, k });
</script>

<Pop titulo={LUGAR[b.lugar].t} sub={LUGAR[b.lugar].faz} tipo="centro" {de} largura={520} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(true, fecha); }}>
      <BannerEmMiniatura b={{ lugar: b.lugar, ...v }} {cupom} />
      <label class="campo"><span>Título</span><input class="entrada" required minlength="3" maxlength="80" placeholder="Comece o ano com a agenda cheia" data-foco bind:value={v.titulo} /></label>
      <label class="campo"><span>Texto, se quiser</span><input class="entrada" maxlength="200" bind:value={v.texto} /></label>
      <div class="dois">
        <label class="campo"><span>O que o botão diz</span><input class="entrada" required minlength="2" maxlength="30" bind:value={v.botao} /></label>
        <label class="campo"><span>Cupom</span><select class="entrada" bind:value={v.cupom_id}><option value="">Sem desconto</option>{#each servem as c (c.id)}<option value={c.id}>{c.codigo}, {quanto(c)}{c.estado === 'vale' ? '' : `, ${estado(c).t.toLowerCase()}`}</option>{/each}</select></label>
        {#each [dia('Primeiro dia', 'de'), dia('Último dia', 'ate')] as d (d.k)}
          <div class="campo"><span>{d.nome}</span><div class="linha"><Data nome={d.nome} valor={v[d.k] as Dia | null} min={hoje} dica={d.k === 'de' ? 'Já' : 'Sem fim'} curto onmuda={(x) => (v[d.k] = x)} />{#if v[d.k]}<button type="button" class="bt solto" onclick={() => (v[d.k] = null)}>Tirar</button>{/if}</div></div>
        {/each}
      </div>
      {#if cupom}<p class="apoio">Com o anúncio no ar, o site já mostra os planos com este desconto, e o botão leva o código junto.</p>{:else if !servem.length}<p class="apoio">Para anunciar um desconto, crie antes um cupom em <a href="#cupons">Cupons</a>.</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <div class="linha"><button class="bt tinta cresce" disabled={indo || v.titulo.trim().length < 3 || v.botao.trim().length < 2}>{b.ligado ? 'Guardar' : 'Pôr no site'}</button>{#if b.ligado}<button type="button" class="bt" disabled={indo} onclick={() => guarda(false, fecha)}>Tirar do site</button>{/if}</div>
    </form>
  {/snippet}
</Pop>

<style>
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  @media (max-width: 480px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
