<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, horaDe, partes } from '../nucleo/tempo';
  import { plural, primeiro } from '../nucleo/texto';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { diz, jaDito } from './chegou';
  import { Dela } from './dela.svelte';
  import Fita from './Fita.svelte';
  import Pedir from './Pedir.svelte';
  import { chegouAgora, nomeDo, quanto, tipoDe } from './regra';
  import type { Curto, Pedido } from './tipos';

  /** As imagens de uma pessoa, na consulta e na ficha. A linha do tempo é a tela; tocar numa visita abre o palco. */
  interface Props { paciente: string; nome: string; atendimento?: string | null; leitura?: boolean; ontexto?: ((t: string) => void) | undefined; onmudou?: () => void }
  const { paciente, nome, atendimento = null, leitura = false, ontexto, onmudou = () => {} }: Props = $props();
  // svelte-ignore state_referenced_locally
  const d = new Dela(paciente);
  const pode = $derived(!leitura && sessao.pode('EditarProntuario'));
  type Aberto = { q: 'visor'; estudo: string; imagem?: string; quadro?: number; de?: Origem | undefined } | { q: 'pedir'; de: Origem } | { q: 'pedido'; p: Pedido; de: Origem } | { q: 'arruma'; e: Curto; de: Origem } | { q: 'sem'; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  let semDono = $state(0);
  let motivo = $state('');
  let indo = $state(false);
  let erro = $state('');
  const novos = $derived(d.estudos.filter((e) => chegouAgora(e, sessao.agora)));
  $effect(() => novos.forEach((e) => jaDito(e.id)));
  const conta = (): Promise<void> => le<{ total: number }>('/imagens/sem-dono?so_total=true').then((r) => void (semDono = r.total), () => {});
  onMount(() => {
    const quer = rota.parametros.get('estudo');
    void d.busca().then(() => {
      if (quer && d.estudos.some((e) => e.id === quer)) pop = { q: 'visor', estudo: quer };
    });
    void conta();
    let t: ReturnType<typeof setTimeout>;
    // O aparelho manda imagem por imagem: junta o susto numa ida só.
    const para = [aoVivo.ouve('mudou', (x) => {
      const m = x as Mudou;
      if (m.tipo !== 'imagem') return;
      clearTimeout(t);
      t = setTimeout(() => {
        void conta();
        void d.busca().then(onmudou);
      }, 350);
    }), aoVivo.ouve('recarregue', () => void d.busca())];
    return () => {
      clearTimeout(t);
      para.forEach((f) => f());
    };
  });
  const fecha = (): void => {
    pop = null;
    motivo = '';
    erro = '';
    if (rota.parametros.get('estudo')) {
      const p = new URLSearchParams(rota.parametros);
      p.delete('estudo');
      rota.vai(location.pathname + (p.size ? `?${p}` : ''), true);
    }
  };
  async function faz(f: () => Promise<unknown>, dito: string, sai: () => void): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await f();
      avisos.mostra(dito);
      sai();
      onmudou();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga')) erro = 'Alguém mexeu neste exame agora. Feche e abra de novo.';
    }
    indo = false;
    void d.busca();
  }
  const dia = (q: string): string => diaCheio(partes(q, sessao.fuso).dia);
</script>

<div class="tudo">
  <header>
    <p class="frase cresce" aria-live="polite">
      {#if !d.pronto && !d.erro}Imagens de {primeiro(nome)}
      {:else if novos.length > 1}Chegaram {novos.length} exames de agora. <span>O último às {horaDe(novos.reduce((a, b) => (a.chegou_em > b.chegou_em ? a : b)).chegou_em, sessao.fuso)}.</span>
      {:else if novos.length}{diz(novos[0]!)} <span>{alta(quanto(novos[0]!))}, às {horaDe(novos[0]!.chegou_em, sessao.fuso)}.</span>
      {:else if d.estudos.length}{plural(d.estudos.length, 'exame de imagem', 'exames de imagem')}. <span>O último em {dia(d.estudos[0]!.feito_em)}.</span>
      {:else if d.pedidos.length}Esperando o aparelho. <span>{primeiro(nome)} já está na lista dele. A imagem entra aqui sozinha.</span>
      {:else}Nenhuma imagem ainda. <span>{pode ? 'Peça o exame e o nome já aparece no aparelho. A imagem volta sozinha para cá.' : 'O que chegar do aparelho aparece aqui.'}</span>{/if}
    </p>
    {#if d.estudos.length}<button class={['bt', { tinta: novos.length }]} onclick={(e) => (pop = { q: 'visor', estudo: (novos[0] ?? d.estudos[0]!).id, de: origemDe(e) })}>Abrir {novos.length ? 'agora' : 'o último'}</button>{/if}
    {#if pode}<button class={['bt', { tinta: d.pronto && !d.estudos.length && !d.pedidos.length }]} onclick={(e) => (pop = { q: 'pedir', de: origemDe(e) })}>Pedir exame</button>{/if}
  </header>

  {#if d.erro}<p class="erro" role="alert">{d.erro}</p><button class="bt" onclick={d.busca}>Tentar de novo</button>
  {:else if !d.pronto}<Osso n={1} alto={200} />
  {:else if d.estudos.length || d.pedidos.length}
    <Fita estudos={d.estudos} pedidos={d.pedidos} medidas={d.medidas} novos={novos.map((e) => e.id)} onabre={(e, de) => (pop = { q: 'visor', estudo: e.id, de })} onpedido={(p, de) => (pop = { q: 'pedido', p, de })} onmedida={(estudo, imagem, quadro, de) => (pop = { q: 'visor', estudo, imagem, quadro, de })} />
  {/if}

  {#if semDono && (pode || sessao.pode('EditarPaciente'))}<button class="sem" onclick={(e) => (pop = { q: 'sem', de: origemDe(e) })}><span class="cresce"><b>{plural(semDono, 'exame chegou', 'exames chegaram')} sem dono</b><small>O aparelho não disse de quem {semDono === 1 ? 'é' : 'são'}. Pode ser de {primeiro(nome)}.</small></span><span>Ver</span></button>{/if}
  {#if d.estudos.length && pode}<details><summary>Um exame não é de {primeiro(nome)}?</summary><ul>{#each d.estudos as e (e.id)}<li><span class="cresce corta">{nomeDo(e)}, {dia(e.feito_em)}</span><button class="bt" onclick={(x) => (pop = { q: 'arruma', e, de: origemDe(x) })}>Arrumar</button></li>{/each}</ul></details>{/if}
</div>

{#if pop?.q === 'visor'}{#await import('./Visor.svelte') then { default: Visor }}{#if pop?.q === 'visor'}<Visor dela={d} abre={pop} {nome} de={pop.de} {leitura} {ontexto} {onmudou} onfecha={fecha} />{/if}{/await}
{:else if pop?.q === 'pedir'}<Pedir {paciente} {nome} {atendimento} de={pop.de} onfecha={fecha} onpediu={() => { void d.busca(); onmudou(); }} />
{:else if pop?.q === 'sem'}{#await import('./SemDono.svelte') then { default: SemDono }}{#if pop?.q === 'sem'}<SemDono de={pop.de} onfecha={fecha} onmudou={() => { void d.busca(); void conta(); onmudou(); }} />{/if}{/await}
{:else if pop?.q === 'pedido'}{const p = $derived(pop.p)}
  <Pop titulo={p.descricao} sub={`${tipoDe(p.modalidade)}, pedido por ${p.por}`} de={pop.de} largura={360} onfecha={fecha}>
    {#snippet children(sai)}
      <p>{primeiro(nome)} já aparece na lista do aparelho, com este número:</p><p class="numero">{p.acesso}</p>
      <p class="apoio">Escolha o nome na lista do aparelho, e a imagem volta para esta ficha sem ninguém digitar nada.</p>
      {#if p.indicacao}<p>{p.indicacao}</p>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if pode}<button class="bt todo" disabled={indo} onclick={() => faz(() => pede('POST', `/imagens/pedidos/${p.id}/cancelar`, { versao: p.versao }), 'Pedido cancelado.', sai)}>Cancelar o pedido</button>{/if}
    {/snippet}
  </Pop>
{:else if pop?.q === 'arruma'}{const e = $derived(pop.e)}
  <Pop titulo="De quem é este exame?" sub="{nomeDo(e)}, {dia(e.feito_em)}" de={pop.de} largura={400} onfecha={fecha}>
    {#snippet children(sai)}
      <label class="campo"><span>O que houve</span><input class="entrada" bind:value={motivo} maxlength="200" placeholder="Nome trocado no aparelho" data-foco /></label>
      <p class="apoio">Fica no histórico, e dá para voltar.</p>
      <fieldset disabled={motivo.trim().length < 3 || indo}>
        <AchaPaciente rotulo="Levar para outra ficha" onescolhe={(x) => x && x.id !== paciente && faz(() => pede('POST', `/imagens/estudos/${e.id}/ligar`, { versao: e.versao, paciente_id: x.id, pedido_id: null, motivo: motivo.trim() }), `Foi para a ficha de ${x.nome}.`, sai)} />
        <div class="linha quebra"><button class="bt" onclick={() => faz(() => pede('POST', `/imagens/estudos/${e.id}/soltar`, { versao: e.versao, motivo: motivo.trim() }), 'O exame voltou a esperar alguém dizer de quem é.', sai)}>Ainda não sei de quem é</button><button class="bt" onclick={() => faz(() => pede('POST', `/imagens/estudos/${e.id}/tirar`, { versao: e.versao, motivo: motivo.trim() }), 'Saiu da ficha.', sai)}>Tirar, é teste do aparelho</button></div>
      </fieldset>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <span class="so-leitor">Só vale depois de dizer o que houve com {pal.bicho ? 'o exame do animal' : 'o exame'}.</span>
    {/snippet}
  </Pop>
{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 18px;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 8px;
  }
  .frase {
    flex: 1 1 260px;
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.015em;
    line-height: 1.35;
  }
  .frase span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  .sem {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: var(--alvo-g);
    padding: 10px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--nevoa);
    font-weight: 550;
    text-align: left;
  }
  .sem:hover {
    border-color: var(--cor);
  }
  .sem small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  summary {
    width: max-content;
    min-height: var(--alvo);
    align-content: center;
    color: var(--tinta-2);
    cursor: pointer;
  }
  details li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 0;
    border-top: 1px solid var(--linha);
  }
  .numero {
    margin: 10px 0;
    padding: 12px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 22px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-align: center;
    user-select: all;
  }
  fieldset {
    display: grid;
    gap: 10px;
    margin: 14px 0 0;
    padding: 0;
    border: 0;
    transition: opacity 180ms;
  }
  fieldset:disabled {
    opacity: 0.45;
  }
</style>
