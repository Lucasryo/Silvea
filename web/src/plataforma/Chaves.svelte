<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import { lista } from '../nucleo/texto';
  import type { Id, Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { ha, milhar } from './console';
  import { FUSO } from './dados';

  /** Para ligar outra ferramenta: ela lê, e nunca muda nada. A chave aparece uma vez, e aqui fica só o resumo dela. */
  type Alcance = 'metricas' | 'auditoria' | 'erros' | 'clinicas';
  interface Chave { id: Id; nome: string; comeco: string; alcance: Alcance[]; quem: string; criada_em: Instante; expira_em: Instante; usada_em: Instante | null; usos: number; cortada_em: Instante | null; vale: boolean }
  const { manda }: { manda: boolean } = $props();
  const ALCANCES: Record<Alcance, { t: string; s: string }> = {
    metricas: { t: 'Medidas', s: 'Pedidos, falhas e tempo, no formato do Prometheus' },
    auditoria: { t: 'Auditoria', s: 'O que a equipe fez, linha a linha, com o selo' },
    erros: { t: 'Erros', s: 'Os abertos, com quantas vezes e onde' },
    clinicas: { t: 'Clínicas', s: 'Nome, plano, situação e uso' },
  };
  let v = $state.raw<Chave[] | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: 'nova' | Chave; de: Origem } | null>(null);
  let nome = $state('');
  let alcance = $state<Alcance[]>(['metricas']);
  let dias = $state<'30' | '90' | '366'>('90');
  let codigo = $state('');
  let feita = $state('');
  let falha = $state('');
  let indo = $state(false);
  const olha = (): Promise<void> => le<{ itens: Chave[] }>('/plataforma/chaves').then((r) => void ((v = r.itens), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void olha());
  const faltam = (c: Chave): number => Math.ceil((Date.parse(c.expira_em) - Date.now()) / 86_400_000);
  const dia = (t: Instante): string => diaCheio(partes(t, FUSO).dia);
  function abre(q: 'nova' | Chave, e: Event): void {
    nome = codigo = feita = falha = '';
    pop = { q, de: origemDe(e) };
  }
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    indo = true;
    falha = '';
    try {
      feita = (await pede<{ chave: string }>('POST', '/plataforma/chaves', { nome: nome.trim(), alcance, dias: Number(dias), codigo: codigo.trim() }, { repete: false })).chave;
      await olha();
    } catch (x) {
      falha = recado(x);
      codigo = '';
    }
    indo = false;
  }
  async function corta(c: Chave, fecha: () => void): Promise<void> {
    indo = true;
    try {
      await pede('DELETE', `/plataforma/chaves/${c.id}`, undefined, { repete: false });
      fecha();
      avisos.mostra(`${c.nome} não lê mais nada.`);
      await olha();
    } catch (x) {
      falha = recado(x);
    }
    indo = false;
  }
  const copia = (t: string, disse: string): Promise<void> => navigator.clipboard.writeText(t).then(() => avisos.mostra(disse), () => avisos.ruim('O navegador não deixou copiar.'));
  const exemplo = $derived(`curl -H "Authorization: Bearer ${feita || 'SUA_CHAVE'}" ${location.origin}/api/v1/plataforma/leitura/${alcance[0] ?? 'metricas'}`);
</script>

<div class="pagina-p">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
  {#if !v}{#if !erro}<Osso n={3} />{/if}
  {:else}
    <div class="linha larga quebra topo"><p class="apoio">Ligam o Grafana, um cofre de auditoria ou a sua planilha. Só leem, com prazo, e nenhuma alcança dado de paciente.</p>{#if manda}<button class="bt tinta" onclick={(e) => abre('nova', e)}>Criar chave</button>{/if}</div>
    {#if !v.length}<Vazio titulo="Nenhuma chave" texto={manda ? '' : 'Só quem é dono cria chave.'} />
    {:else}<ul>{#each v as c (c.id)}<li class={{ fora: !c.vale }}><span class="cresce"><b>{c.nome}</b><small>{c.comeco}…, lê {lista(c.alcance.map((a) => ALCANCES[a].t.toLowerCase()))}. Criada por {c.quem} em {dia(c.criada_em)}.</small></span>
        <span class="lado"><b>{c.cortada_em ? `Cortada em ${dia(c.cortada_em)}` : faltam(c) <= 0 ? `Venceu em ${dia(c.expira_em)}` : faltam(c) <= 14 ? `Vence em ${faltam(c)} dias` : `Vale até ${dia(c.expira_em)}`}</b><small>{c.usada_em ? `${c.usos === 1 ? '1 uso' : `${milhar(c.usos)} usos`}, o último ${ha(c.usada_em)}` : 'Nunca foi usada'}</small></span>
        {#if manda && c.vale}<button class="bt solto" onclick={(e) => abre(c, e)}>Cortar</button>{/if}</li>{/each}</ul>{/if}
  {/if}
</div>
{#if pop}{const q = $derived(pop!.q)}
  {#if q === 'nova'}<Pop capa="aparelho" titulo={feita ? 'A chave aparece só agora' : 'Criar chave de leitura'} sub={feita ? 'Guarde no cofre da outra ferramenta. Perdeu, crie outra.' : ''} de={pop.de} largura={460} onfecha={() => (pop = null)}>{#snippet children(fecha)}
      {#if feita}<div class="pilha"><p class="chave">{feita}</p><button class="bt tinta todo" data-foco onclick={() => copia(feita, 'Chave copiada.')}>Copiar a chave</button><div><p class="rotulo">Para provar</p><p class="chave miuda">{exemplo}</p><button class="bt solto" onclick={() => copia(exemplo, 'Comando copiado.')}>Copiar o comando</button></div><button class="bt todo" onclick={fecha}>Já guardei</button></div>
      {:else}<form class="pilha" onsubmit={cria}>
          <label class="campo"><span>Para que serve</span><input class="entrada" required minlength="2" maxlength="60" placeholder="Grafana da operação" data-foco bind:value={nome} /></label>
          <fieldset><legend class="rotulo">O que ela lê</legend>{#each Object.entries(ALCANCES) as [k, a] (k)}<label class="opcao"><input type="checkbox" value={k} bind:group={alcance} /><span><b>{a.t}</b><small>{a.s}</small></span></label>{/each}</fieldset>
          <div class="campo"><span>Vale por</span><Segmento nome="Vale por" cheio opcoes={[{ v: '30', t: '30 dias' }, { v: '90', t: '90 dias' }, { v: '366', t: '1 ano' }]} valor={dias} onmuda={(d) => (dias = d)} /></div>
          <label class="campo"><span>O código do seu aplicativo, agora</span><input class="entrada codigo" required inputmode="numeric" autocomplete="one-time-code" maxlength="12" bind:value={codigo} /></label>
          {#if falha}<p class="erro" role="alert">{falha}</p>{/if}
          <button class="bt tinta todo" disabled={indo || !alcance.length || codigo.trim().length < 6}>Criar chave</button>
        </form>{/if}
    {/snippet}</Pop>
  {:else}<Pop titulo="Cortar {q.nome}" sub="Para de ler na hora, e não volta. Quem usa precisa de outra chave." de={pop.de} largura={340} onfecha={() => (pop = null)}>{#snippet children(fecha)}{#if falha}<p class="erro" role="alert">{falha}</p>{/if}<button class="bt critico todo" data-foco disabled={indo} onclick={() => corta(q, fecha)}>Cortar agora</button>{/snippet}</Pop>{/if}{/if}

<style>
  .topo {
    margin-bottom: 14px;
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  li {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 18px;
    min-height: 62px;
    padding: 10px 16px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .cresce {
    min-width: min(100%, 280px);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .lado {
    text-align: right;
  }
  .fora b {
    color: var(--tinta-3);
  }
  .opcao {
    display: flex;
    gap: 12px;
    padding: 8px 0;
  }
  input[type='checkbox'] {
    flex: none;
    width: 18px;
    height: 18px;
    margin-top: 1px;
    accent-color: var(--cor);
  }
  .chave {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-weight: 600;
    overflow-wrap: anywhere;
    user-select: all;
  }
  .miuda {
    margin: 6px 0;
    font-size: 13px;
    font-weight: 400;
  }
  .codigo {
    font-size: 17px;
    letter-spacing: 0.12em;
  }
  @media (max-width: 620px) {
    .lado {
      flex: 1;
      text-align: left;
    }
  }
</style>
