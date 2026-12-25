<script lang="ts" module>
  import type { Aparelho, Pacs, Pasta, Ponte } from './tipos';
  export type Coisa = { q: 'aparelho'; a: Aparelho | null; /** Veio de Aceitar, e falta o endereço. */ aceita?: boolean } | { q: 'pacs'; p: Pacs | null } | { q: 'pasta'; p: Pasta | null } | { q: 'ponte'; p: Ponte } | { q: 'ajustes' };
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { tipoDe, tiposDe } from './regra';
  import type { Tela } from './tipos';

  /** Cada ponta do caminho aberta: o que ela é, mudar e tirar. */
  interface Props { c: Coisa; tela: Tela; de: Origem; onmudou: (t: Tela | null) => void; onfecha: () => void }
  const { c, tela, de, onmudou, onfecha }: Props = $props();
  const x = untrack(() => c);
  const tipos = tiposDe(sessao.areas);
  const g = untrack(() => ({
    nome: x.q === 'aparelho' ? (x.a?.nome ?? '') : x.q === 'pacs' ? (x.p?.nome ?? '') : '',
    ae: x.q === 'aparelho' ? (x.a?.ae ?? '') : x.q === 'pacs' ? (x.p?.ae ?? '') : tela.ajustes.ae,
    ip: x.q === 'aparelho' ? (x.a?.ip ?? '') : x.q === 'pacs' ? (x.p?.endereco ?? '') : '',
    porta: String(x.q === 'pacs' ? (x.p?.porta ?? 104) : tela.ajustes.porta),
    modalidade: x.q === 'aparelho' ? (x.a?.modalidade ?? '') : x.q === 'pasta' ? (x.p?.modalidade ?? '') : '',
    caminho: x.q === 'pasta' ? (x.p?.caminho ?? '') : '',
    dias: String(tela.ajustes.guarda_dias),
    motivo: '',
  }));
  let v = $state(g);
  let indo = $state(false);
  let erro = $state('');
  let corta = $state(false);
  /** Sem endereço, qualquer máquina com aquele nome entraria. Só passa se a pessoa disser que é isso mesmo. */
  let qualquer = $state(untrack(() => x.q === 'aparelho' && x.a?.situacao === 'aceito' && !x.a.ip));
  const TITULO = { aparelho: 'Aparelho', pacs: 'PACS', pasta: 'Pasta vigiada', ponte: '', ajustes: 'Ajustes da Ponte' };
  const titulo = x.q === 'ponte' ? x.p.maquina : x.q === 'aparelho' && x.a ? x.a.nome : x.q === 'pacs' && x.p ? x.p.nome : TITULO[x.q];
  const nada = (t: string): string | null => t.trim() || null;
  const pronto = $derived(x.q === 'aparelho' ? v.nome.trim() && v.ae.trim() && (v.ip.trim() || qualquer) : x.q === 'pacs' ? v.nome.trim() && v.ae.trim() && v.ip.trim() : x.q === 'pasta' ? v.caminho.trim() : true);
  async function manda(metodo: 'POST' | 'PATCH' | 'PUT' | 'DELETE', caminho: string, corpo: unknown, dito: string, fecha: () => void): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      onmudou((await pede<Tela | null>(metodo, caminho, corpo)) ?? null);
      avisos.mostra(dito);
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  function guarda(fecha: () => void): void {
    if (x.q === 'aparelho') {
      const corpo = { nome: v.nome.trim(), ae: v.ae.trim(), ip: nada(v.ip), modalidade: nada(v.modalidade), qualquer_endereco: qualquer && !v.ip.trim() };
      if (x.a) void manda('PATCH', `/imagens/aparelhos/${x.a.id}`, { nome: corpo.nome, ip: corpo.ip, modalidade: corpo.modalidade, qualquer_endereco: corpo.qualquer_endereco, versao: x.a.versao, ...(x.aceita ? { situacao: 'aceito' } : {}) }, x.aceita ? `${corpo.nome} já pode mandar.` : 'Aparelho guardado.', fecha);
      else void manda('POST', '/imagens/aparelhos', { ...corpo, id: uuid7() }, `${corpo.nome} já pode mandar.`, fecha);
    } else if (x.q === 'pacs') void manda('PUT', `/imagens/pacs/${x.p?.id ?? uuid7()}`, { versao: x.p?.versao ?? 0, nome: v.nome.trim(), ae: v.ae.trim(), endereco: v.ip.trim(), porta: +v.porta }, 'PACS guardado. Teste para ver se ele responde.', fecha);
    else if (x.q === 'pasta') void manda('PUT', `/imagens/pastas/${x.p?.id ?? uuid7()}`, { versao: x.p?.versao ?? 0, caminho: v.caminho.trim(), modalidade: nada(v.modalidade) }, 'Pasta guardada. Falta permitir na tela da Ponte.', fecha);
    else if (x.q === 'ajustes') void manda('PATCH', '/imagens/ajustes', { versao: tela.ajustes.versao, ae: v.ae.trim(), porta: +v.porta, guarda_dias: +v.dias }, 'Ajustes guardados. A Ponte pega em até meio minuto.', fecha);
  }
  const some = $derived(x.q === 'aparelho' && x.a ? `/imagens/aparelhos/${x.a.id}` : x.q === 'pacs' && x.p ? `/imagens/pacs/${x.p.id}` : x.q === 'pasta' && x.p ? `/imagens/pastas/${x.p.id}` : '');
</script>

{#snippet tipoDeExame()}<label class="campo"><span>Que exame faz</span><select class="entrada" bind:value={v.modalidade}><option value="">Qualquer um</option>{#each tipos as [m, t] (m)}<option value={m}>{t}</option>{/each}{#if v.modalidade && !tipos.some((t) => t[0] === v.modalidade)}<option value={v.modalidade}>{tipoDe(v.modalidade)}</option>{/if}</select></label>{/snippet}

<Pop {titulo} {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    {#if x.q === 'ponte'}
      <p>Ligada por {x.p.por}. {x.p.programa ? `Versão ${x.p.programa}.` : ''}</p>
      {#if !corta}<p class="apoio">Perdeu o computador ou trocou de máquina? Corte: ela para de entrar na hora, e o que já chegou continua nas fichas.</p><button class="bt todo" onclick={() => (corta = true)}>Cortar esta Ponte</button>
      {:else}<label class="campo"><span>Por que cortar</span><input class="entrada" bind:value={v.motivo} maxlength="200" data-foco /></label><p class="apoio">Não volta. Para ligar de novo, gere outro código.</p><button class="bt critico todo" disabled={v.motivo.trim().length < 3 || indo} onclick={() => manda('POST', `/imagens/pontes/${x.p.id}/cortar`, { motivo: v.motivo.trim() }, `${x.p.maquina} foi cortada.`, fecha)}>Cortar agora</button>{/if}
    {:else}
      <form onsubmit={(e) => { e.preventDefault(); guarda(fecha); }}>
        {#if x.q === 'aparelho' || x.q === 'pacs'}
          <label class="campo"><span>Como a clínica chama</span><input class="entrada" bind:value={v.nome} maxlength="60" placeholder={x.q === 'pacs' ? 'PACS da clínica' : 'Ultrassom da sala 2'} data-foco={x.q === 'pacs' ? !x.p : !x.a} /></label>
          <label class="campo"><span>Nome dele na rede (AE title)</span><input class="entrada" bind:value={v.ae} maxlength="16" spellcheck="false" autocapitalize="characters" readonly={x.q === 'aparelho' && Boolean(x.a)} /></label>
          <label class="campo"><span>{x.q === 'pacs' ? 'Endereço' : 'Endereço na rede'}</span><input class="entrada" bind:value={v.ip} maxlength="100" placeholder="192.168.0.30" spellcheck="false" inputmode="url" /></label>
          {#if x.q === 'pacs'}<label class="campo"><span>Porta</span><input class="entrada curta" bind:value={v.porta} inputmode="numeric" maxlength="5" /></label>{:else}
            {#if !v.ip.trim()}<label class="qualquer"><input type="checkbox" bind:checked={qualquer} /><span>Aceitar de qualquer endereço. Qualquer máquina da rede com este nome vai poder mandar.</span></label>{/if}
            {@render tipoDeExame()}
          {/if}
        {:else if x.q === 'pasta'}
          <label class="campo"><span>Onde o aparelho salva</span><input class="entrada" bind:value={v.caminho} maxlength="300" placeholder="C:\Exames" spellcheck="false" data-foco /></label>
          {@render tipoDeExame()}
          <p class="apoio">Para aparelho que salva PDF ou foto em vez de falar com a rede. Quem está no computador da Ponte ainda precisa permitir a pasta na tela dela. O nome da subpasta ajuda a achar de quem é.</p>
        {:else}
          <label class="campo"><span>Nome da Ponte na rede (AE title)</span><input class="entrada" bind:value={v.ae} maxlength="16" spellcheck="false" /></label>
          <label class="campo"><span>Porta</span><input class="entrada curta" bind:value={v.porta} inputmode="numeric" maxlength="5" /></label>
          <label class="campo"><span>Dias com a cópia no computador</span><input class="entrada curta" bind:value={v.dias} inputmode="numeric" maxlength="3" /></label>
          <p class="apoio">Zero não deixa cópia nenhuma depois que a imagem chega aqui. Mudou nome ou porta, mude também no menu de cada aparelho.</p>
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" disabled={!pronto || indo}>{x.q === 'aparelho' && x.aceita ? 'Aceitar' : 'Guardar'}</button>
        {#if some}<button type="button" class="bt solto todo" disabled={indo} onclick={() => manda('DELETE', some, undefined, 'Saiu da lista.', fecha)}>Tirar da lista</button>{/if}
      </form>
    {/if}
    {#if x.q === 'ponte' && erro}<p class="erro" role="alert">{erro}</p>{/if}
  {/snippet}
</Pop>

<style>
  form {
    display: grid;
    gap: 14px;
  }
  .qualquer {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    min-height: var(--alvo);
    line-height: 1.45;
  }
  .curta {
    width: 120px;
  }
  p + :global(button) {
    margin-top: 12px;
  }
</style>
