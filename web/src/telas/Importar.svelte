<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import { dizPasso, PLANILHAS, quantos, type Resumo } from '../importar/regra';
  import Traz from '../importar/Traz.svelte';
  import Uma from '../importar/Uma.svelte';
  import { ehErro, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { guardaNoAparelho, pega, tamanho } from '../nucleo/envio';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** A porta de entrada e a de saída dos dados. O que entra se confere antes e se desfaz depois; o que sai é tudo. */
  let l = $state.raw<Resumo[]>([]);
  let erro = $state('');
  let leva = $state.raw<Origem | null>(null);
  let cheio = $state('');
  const id = $derived(rota.pedacos[1] ?? null);
  const vista = $derived(l.find((x) => x.id === id));
  const busca = (): Promise<void> => le<{ itens: Resumo[] }>('/importacoes').then((r) => { l = r.itens; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const nome = (r: Resumo): string => PLANILHAS.find((c) => c.v === r.tipo)!.t;
  async function baixa(pin: string, fecha: () => void): Promise<void> {
    cheio = '';
    let saiu: Awaited<ReturnType<typeof pega>>;
    try {
      saiu = await pega('/levar', { pin });
    } catch (e) {
      // Não é o PIN: é a vez. O recado fica calmo e diz que nada se perdeu.
      if (!ehErro(e, 'levar_ocupado', 'ja_levando')) throw e;
      return void (cheio = recado(e));
    }
    const { blob, nome } = saiu;
    guardaNoAparelho(blob, nome || 'dados-da-clinica.zip');
    avisos.mostra(`Pronto: ${tamanho(blob.size)} baixados. Guarde em lugar seguro.`);
    fecha();
  }
</script>

{#if id}
  <Faixa><a class="bt solto volta" href="/importar" {@attach liga}><Icone nome="esq" t={16} />Todas</a><p class="cresce corta"><b>{vista ? nome(vista) : 'Planilha'}</b> <span class="apoio">{vista?.arquivo ?? ''}</span></p></Faixa>
  <div class="pagina">{#key id}<Uma {id} onmudou={busca} />{/key}</div>
{:else}
  <div class="pagina pilha">
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
    <Grupo titulo="Trazer de uma planilha" sub="Nada entra antes de você conferir, e tudo que entra se desfaz"><Traz onpronto={async (x) => { await busca(); rota.vai(`/importar/${x}`); }} /></Grupo>
    {#if l.length}
      <Tabela nome="O que já veio">
        {#snippet alto()}<th>Planilha</th><th>Linhas</th><th>Quando</th><th class="larga">Quem trouxe</th><th>Situação</th>{/snippet}
        {#snippet linhas()}{#each l as r (r.id)}
          <tr data-id={r.id} class="toca" onclick={naLinha(() => rota.vai(`/importar/${r.id}`))}>
            <td class="um"><a class="nome" href="/importar/{r.id}" {@attach liga}>{r.arquivo}</a></td>
            <td class="tres">{quantos(r.total, r.tipo)}</td><td class="apagado">{alta(diaFalado(partes(r.criada_em, sessao.fuso).dia, sessao.hoje))}</td><td class="larga apagado">{r.criada_por}</td>
            <td class="dois"><span class={['etiqueta', { feito: r.situacao === 'pronta', atencao: r.situacao === 'lida' || r.situacao === 'conferida' }]}>{dizPasso(r)}</span></td>
          </tr>{/each}{/snippet}
      </Tabela>
    {/if}
    {#if sessao.tem('levar_dados')}
      <Grupo titulo="Baixar o que é da clínica"><Item nome="Todos os dados, num arquivo só" diz="Planilhas que abrem em qualquer lugar. São seus, e você leva quando quiser."><button class="bt" onclick={(e) => (leva = origemDe(e))}><Icone nome="baixa" t={16} />Baixar tudo</button></Item></Grupo>
    {/if}
  </div>
{/if}
{#if leva}<Pop titulo="Baixar todos os dados?" sub="O arquivo tem nome, telefone e saúde de todo mundo. Quem tiver o arquivo lê tudo." de={leva} largura={380} onfecha={() => { leva = null; cheio = ''; }}>{#snippet children(fecha)}<div class="pilha"><p class="apoio">Vai o que o seu acesso permite ver. O download fica no histórico com o seu nome.{sessao.pode('VerProntuario') ? '' : ' Sem acesso ao prontuário, ele não vai junto.'}</p>{#if cheio}<p class="espera surge" role="status"><b>O PIN está certo.</b> {cheio}</p>{/if}<Pin acao={cheio ? 'Tentar de novo' : 'Baixar agora'} foco onassina={(pin) => baixa(pin, fecha)} /></div>{/snippet}</Pop>{/if}

<style>
  .volta {
    margin-left: -10px;
  }
  .espera {
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  b {
    font-weight: 600;
  }
</style>
