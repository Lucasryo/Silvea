<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onDestroy, untrack } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { noAppDoIphone } from '../nucleo/aparelho';
  import { guardaNoAparelho, paraVer, pega, tamanho } from '../nucleo/envio';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, diaCheio, partes } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Anexo, TipoAnexo } from './exames';

  /** O papel grande de um lado, o que se faz com ele do outro. As setas passam para o próximo sem fechar. */
  interface Props { paciente: Id; itens: Anexo[]; i: number; de: Origem; onfecha: () => void; onmudou: () => void }
  const { paciente, itens, i, de, onfecha, onmudou }: Props = $props();
  // svelte-ignore state_referenced_locally
  let vez = $state(i);
  // svelte-ignore state_referenced_locally
  let l = $state.raw(itens);
  let ver = $state.raw<{ url: string; tipo: 'pdf' | 'imagem'; blob: Blob } | null>(null);
  let erro = $state('');
  let modo = $state<'' | 'resultado' | 'retira'>('');
  let grande = $state(false);
  const a = $derived(l[vez]!);
  const muda = $derived(a.tipo === 'documento' ? sessao.pode('EditarPaciente') : sessao.pode('EditarProntuario') || (a.enviado_por === sessao.eu?.usuario.id && sessao.pode('VerProntuario')));
  const TIPO: Record<TipoAnexo, string> = { exame: 'Exame', laudo: 'Laudo', foto: 'Foto', documento: 'Documento' };
  const solta = (): void => {
    if (ver) URL.revokeObjectURL(ver.url);
    ver = null;
  };
  let corta: AbortController | undefined;
  onDestroy(() => {
    corta?.abort();
    solta();
  });
  async function abre(x: Anexo): Promise<void> {
    // O que ficou para trás para de descer: senão ele divide a internet com o que a pessoa quer ver.
    corta?.abort();
    const c = (corta = new AbortController());
    solta();
    erro = '';
    grande = false;
    try {
      const { blob } = await pega(`/anexos/${x.id}/arquivo`, undefined, {}, c.signal);
      const v = await paraVer(blob);
      if (c.signal.aborted) return void (v && URL.revokeObjectURL(v.url));
      if (v) ver = { ...v, blob };
      else erro = 'Este arquivo não abre aqui.';
    } catch (e) {
      if (!c.signal.aborted) erro = recado(e);
    }
  }
  $effect(() => {
    // Só trocar de arquivo busca de novo. Mudar o nome não.
    void vez;
    untrack(() => void abre(l[vez]!));
  });
  function anda(d: number): void {
    modo = '';
    vez = (vez + d + l.length) % l.length;
  }
  const troca = (n: Anexo): void => {
    // Trocar só os dados: o papel aberto não pisca.
    Object.assign(l[vez]!, n);
    l = [...l];
  };
  async function guarda(m: Partial<Pick<Anexo, 'titulo' | 'tipo' | 'feito_em'>>): Promise<void> {
    const antes = Object.fromEntries(Object.keys(m).map((k) => [k, a[k as keyof Anexo]])), id = a.id;
    try {
      const n = await pede<Anexo>('PATCH', `/anexos/${id}`, { versao: a.versao, ...m });
      troca(n);
      onmudou();
      avisos.mostra('Arquivo mudado.', () => void pede('PATCH', `/anexos/${id}`, { versao: n.versao, ...antes }).then(onmudou, (e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) onmudou();
      l = [...l];
    }
  }
  const iphone = noAppDoIphone();
  const guardaEste = (): void => void (ver && guardaNoAparelho(ver.blob, `${a.titulo}.${a.formato}`));
  const TECLA: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1 };
</script>

<svelte:window onkeydown={(e) => l.length > 1 && !modo && TECLA[e.key] && !(e.target as HTMLElement).closest('input,textarea') && anda(TECLA[e.key]!)} />
<Pop titulo={a.titulo} sub="{TIPO[a.tipo]}{a.feito_em ? ` de ${diaCheio(a.feito_em)}` : ''}" {de} tipo="centro" largura={1120} {onfecha}>
  {#snippet children(fecha)}
    <div class="dois">
      <div class={['palco', { grande }]}>
        {#if ver?.tipo === 'pdf' && (iphone || !navigator.pdfViewerEnabled)}<div class="semvisor"><p>{iphone ? 'O PDF abre na folha do aparelho.' : 'Este navegador não mostra PDF aqui dentro.'}</p>{#if iphone}<button class="bt tinta" onclick={guardaEste}>Abrir</button>{:else}<a class="bt tinta" href={ver.url} target="_blank" rel="noopener">Abrir em outra aba</a>{/if}</div>
        {:else if ver?.tipo === 'pdf'}<iframe src="{ver.url}#navpanes=0&view=FitH" title={a.titulo}></iframe>
        {:else if ver}<button aria-label={grande ? 'Ver inteiro' : 'Ver de perto'} onclick={() => (grande = !grande)}><img class="surge" src={ver.url} alt={a.titulo} /></button>
        {:else if erro}<p class="erro">{erro}</p>{:else}<span class="girando"></span>{/if}
      </div>
      <aside>
        {#if modo === 'resultado'}{#await import('./Resultado.svelte') then { default: Resultado }}<Resultado id={paciente} anexo={a} onvolta={() => (modo = '')} onpronto={(x) => { onmudou(); avisos.mostra(`${x.nome} entrou na linha do tempo.`, () => void pede('POST', `/exames/${x.id}/retirar`, { versao: x.versao, motivo: 'Desfeito logo depois de guardar' }).then(onmudou, (e: unknown) => avisos.ruim(recado(e)))); fecha(); }} />{/await}
        {:else if modo === 'retira'}{#await import('./Retira.svelte') then { default: Retira }}<Retira acao="Retirar o arquivo" ideias={[`É de ${pal.outra}`, 'Está repetido', 'Enviado por engano']} onvolta={() => (modo = '')} onfaz={async (motivo) => { const x = a; const n = await pede<Anexo>('POST', `/anexos/${x.id}/excluir`, { versao: x.versao, motivo }); avisos.mostra('Arquivo retirado.', () => void pede('POST', `/anexos/${x.id}/voltar`, { versao: n.versao }).then(onmudou, (e: unknown) => avisos.ruim(recado(e)))); onmudou(); fecha(); }} />{/await}
        {:else}
          <div class="pilha">
            {#if a.excluido_em}<p class="nota">Retirado: {a.excluido_motivo}</p><button class="bt tinta todo" onclick={() => pede('POST', `/anexos/${a.id}/voltar`, { versao: a.versao }).then(() => { onmudou(); avisos.mostra('Arquivo de volta.'); fecha(); }, (e: unknown) => avisos.ruim(recado(e)))}>Trazer de volta</button>
            {:else}
              {#if a.tipo !== 'documento' && a.tipo !== 'foto' && sessao.pode('EditarProntuario')}<button class="bt tinta todo" onclick={() => (modo = 'resultado')}>Escrever os resultados</button>{/if}
              {#if muda}
                <label class="campo"><span>Nome</span><input class="entrada" maxlength="160" value={a.titulo} onchange={(e) => e.currentTarget.value.trim() ? void guarda({ titulo: e.currentTarget.value.trim() }) : (e.currentTarget.value = a.titulo)} /></label>
                <div class="linha quebra" role="radiogroup" aria-label="Tipo">{#each Object.entries(TIPO) as [v, t] (v)}{#if v !== 'documento' || sessao.pode('EditarPaciente')}<button class="pilula" role="radio" aria-checked={a.tipo === v} onclick={() => a.tipo !== v && void guarda({ tipo: v as TipoAnexo })}>{t}</button>{/if}{/each}</div>
                <label class="campo"><span>Feito em</span><input class="entrada" type="date" max={sessao.hoje} value={a.feito_em ?? ''} onchange={(e) => void guarda({ feito_em: e.currentTarget.value || null })} /></label>
              {/if}
            {/if}
            <p class="apoio">Enviado por {a.enviado_por_nome}, {diaFalado(partes(a.enviado_em, sessao.fuso).dia, sessao.hoje)}. {a.formato.toUpperCase()}, {tamanho(a.tamanho)}.</p>
            <div class="linha quebra">
              {#if ver}{#if !iphone}<a class="bt" href={ver.url} target="_blank" rel="noopener">Abrir em outra aba</a>{/if}<button class="bt" onclick={guardaEste}>{iphone ? 'Abrir ou guardar' : 'Baixar'}</button>{/if}
              {#if muda && !a.excluido_em}<button class="bt solto critico" onclick={() => (modo = 'retira')}>Retirar</button>{/if}
            </div>
            {#if l.length > 1}<div class="linha larga passa"><button class="bt so" aria-label="Anterior" onclick={() => anda(-1)}><Icone nome="esq" /></button><span class="miudo">{vez + 1} de {l.length}</span><button class="bt so" aria-label="Próximo" onclick={() => anda(1)}><Icone nome="dir" /></button></div>{/if}
          </div>
        {/if}
      </aside>
    </div>
  {/snippet}
</Pop>

<style>
  .dois {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 360px;
    gap: 24px;
  }
  .palco {
    display: grid;
    place-items: center;
    height: min(72vh, 760px);
    border-radius: var(--r);
    background: var(--nevoa);
    overflow: hidden;
  }
  .palco.grande {
    display: block;
    overflow: auto;
  }
  .palco button {
    width: 100%;
    height: 100%;
    cursor: zoom-in;
  }
  .grande button {
    height: auto;
    cursor: zoom-out;
  }
  .semvisor {
    display: grid;
    justify-items: center;
    gap: 14px;
    padding: 20px;
    text-align: center;
  }
  iframe,
  img {
    display: block;
    width: 100%;
    height: 100%;
    border: 0;
    object-fit: contain;
  }
  .grande img {
    width: max(180%, 900px);
    height: auto;
    max-width: none;
  }
  aside {
    min-width: 0;
    max-height: min(72vh, 760px);
    overflow: auto;
    padding: 2px;
  }
  .nota {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .passa {
    margin-top: 4px;
  }
  @media (max-width: 860px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
    .palco {
      height: 46vh;
    }
    aside {
      max-height: none;
    }
  }
</style>
