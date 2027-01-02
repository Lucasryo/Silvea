<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { ha } from './console';
  import type { ProvedorDaNuvem } from './empresa';
  import { posso } from './posso.svelte';

  /** Quem guarda o certificado em nuvem de cada médico. Sem credencial aqui, o nome não aparece em clínica nenhuma. */
  const ROTA = '/plataforma/provedores/nuvem';
  const f = new Fonte<{ volta_em: string; itens: ProvedorDaNuvem[] }>(() => ROTA);
  onMount(() => void f.olha());
  let aberto = $state.raw<{ id: string; de: Origem } | null>(null);
  let cliente = $state('');
  let segredo = $state('');
  let endereco = $state('');
  let erro = $state('');
  let indo = $state(false);
  let provando = $state('');
  let copiou = $state(false);
  function abre(e: Event, p: ProvedorDaNuvem): void {
    cliente = p.cliente ?? '';
    endereco = p.endereco ?? p.endereco_pronto ?? '';
    segredo = erro = '';
    copiou = false;
    aberto = { id: p.id, de: origemDe(e) };
  }
  const copia = (): Promise<void> => navigator.clipboard.writeText(f.v!.volta_em).then(() => void (copiou = true), () => avisos.ruim('O navegador não deixou copiar. Selecione o endereço e copie.'));
  async function prova(p: ProvedorDaNuvem): Promise<void> {
    provando = p.id;
    try {
      const r = await pede<{ chegou: boolean; erro: string | null }>('POST', `${ROTA}/${p.id}/provar`, {}, { repete: false });
      if (r.chegou) avisos.mostra(`O ${p.nome} reconheceu a Silvea. Falta assinar uma vez com um certificado de verdade.`);
      else avisos.ruim(`O ${p.nome} ${r.erro}.`);
      void f.olha();
    } catch (x) {
      avisos.ruim(recado(x));
    }
    provando = '';
  }
  async function guarda(p: ProvedorDaNuvem, ligado: boolean, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      f.v = await pede('PUT', `${ROTA}/${p.id}`, { versao: p.versao, ligado, ...(ligado && { cliente: cliente.trim(), endereco: endereco.trim(), ...(segredo.trim() && { segredo: segredo.trim() }) }) }, { repete: false });
      fecha();
      avisos.mostra(ligado ? `${p.nome} ligado. Prove para conferir.` : `${p.nome} desligado. Ninguém mais assina por ele.`);
    } catch (x) {
      erro = recado(x);
      if (ehErro(x, 'versao_antiga')) void f.olha();
    }
    indo = false;
  }
</script>

<Espera {f} n={2} />
{#if f.v}
  <article>
    <h2>Certificado em nuvem</h2><p>O médico autoriza no aplicativo dele e assina só com o PIN. Cada prestador dá uma credencial para a Silvea. Quem não tem credencial não aparece para a clínica, e o módulo se solta em Recursos.</p>
    <ul>{#each f.v.itens as p (p.id)}<li><div class="cresce"><b>{p.nome}</b><small>{p.empresa}{p.ligado ? `, ligado${p.final ? `, o segredo termina em ${p.final}` : ''}${p.mudou_em ? `. Mudou ${ha(p.mudou_em)}` : ''}` : ', sem credencial'}.</small>{#if p.ligado && p.ultimo_erro}<small class="mal" role="status">{p.usado_em ? `${ha(p.usado_em)}, ` : ''}o {p.nome} {p.ultimo_erro}.</small>{:else if p.ligado && p.usado_em}<small>Respondeu {ha(p.usado_em)}.</small>{/if}</div>
      {#if posso('equipe')}{#if p.ligado}<button class="bt" disabled={provando !== ''} aria-label="Provar o {p.nome}" onclick={() => prova(p)}>{provando === p.id ? 'Provando' : 'Provar'}</button>{/if}<button class="bt" aria-label="{p.ligado ? 'Trocar' : 'Ligar'} o {p.nome}" onclick={(e) => abre(e, p)}>{p.ligado ? 'Trocar' : 'Ligar'}</button>{/if}</li>{/each}</ul>
  </article>
{/if}
{#if aberto}{const p = $derived(f.v!.itens.find((i) => i.id === aberto!.id)!)}<Pop capa="assina" titulo={p.nome} sub={p.pede} de={aberto.de} largura={440} onfecha={() => (aberto = null)}>{#snippet children(fecha)}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(p, true, fecha); }}>
  <div class="campo"><span>1. Cadastre lá este endereço de volta</span><div class="lugar"><code>{f.v!.volta_em}</code><button type="button" class="bt" onclick={copia}>{copiou ? 'Copiado' : 'Copiar'}</button></div><small>É um só para todas as clínicas.</small></div>
  <label class="campo"><span>2. O client_id</span><input class="entrada" autocomplete="off" autocapitalize="off" spellcheck="false" required maxlength="400" bind:value={cliente} /></label>
  <label class="campo"><span>3. O client_secret</span><input class="entrada" type="password" autocomplete="off" required={!p.final} maxlength="400" bind:value={segredo} /><small>{p.final ? `Em branco, fica o que termina em ${p.final}.` : 'Fica cifrado e não volta para a tela.'}</small></label>
  <label class="campo"><span>4. O endereço do serviço</span><input class="entrada" type="url" required maxlength="300" autocapitalize="off" spellcheck="false" placeholder="https://exemplo.com.br/v0/oauth" bind:value={endereco} /><small>{p.endereco_pronto ? 'Já vem o que o prestador publica. Mude só se ele mandar outro.' : 'O que o prestador mandou, até /oauth.'}{p.endereco_de_ensaio ? ` O de ensaio é ${p.endereco_de_ensaio}` : ''}</small></label>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}<button class="bt tinta todo" disabled={indo}>{p.ligado ? 'Guardar' : 'Ligar'}</button>{#if p.ligado}<button type="button" class="bt critico todo" disabled={indo} onclick={() => guarda(p, false, fecha)}>Desligar e apagar o segredo</button>{/if}</form>{/snippet}</Pop>{/if}

<style>
  article {
    max-width: 760px;
    margin-bottom: 14px;
    padding: 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  h2 {
    font-size: 16px;
    font-weight: 600;
  }
  article > p {
    max-width: 58ch;
    margin-top: 4px;
    color: var(--tinta-2);
  }
  ul {
    margin-top: 12px;
    list-style: none;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  .cresce {
    min-width: 180px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .mal {
    color: var(--atencao);
  }
  .lugar {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  code {
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    border-radius: var(--r-p);
    background: var(--bandeja);
    font-size: 13px;
    overflow-wrap: anywhere;
    user-select: all;
  }
</style>
