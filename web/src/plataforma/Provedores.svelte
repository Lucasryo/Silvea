<script lang="ts">
  import { onMount } from 'svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { ha } from './console';
  import type { Provedor } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { posso } from './posso.svelte';

  /** O que a própria Silvea contrata para funcionar. Hoje, só o correio dos avisos. A chave entra e não volta. */
  const f = new Fonte<Provedor>(() => '/plataforma/provedores/email');
  onMount(() => void f.olha());
  let de = $state.raw<Origem | null>(null);
  let segredo = $state('');
  let remetente = $state('');
  let servidor = $state('');
  let porta = $state(587);
  let usuario = $state('');
  let erro = $state('');
  let indo = $state(false);
  function abre(e: Event): void {
    const v = f.v!;
    segredo = erro = '';
    remetente = v.remetente ?? '';
    servidor = v.servidor ?? '';
    porta = v.porta ?? 587;
    usuario = v.usuario ?? '';
    de = origemDe(e);
  }
  async function guarda(ligado: boolean, fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      f.v = await pede<Provedor>('PUT', '/plataforma/provedores/email', { versao: f.v!.versao, ligado, ...(ligado && { remetente: remetente.trim(), servidor: servidor.trim(), porta: Number(porta), usuario: usuario.trim(), ...(segredo.trim() && { segredo: segredo.trim() }) }) }, { repete: false });
      fecha();
      avisos.mostra(ligado ? 'Correio dos avisos ligado.' : 'Correio dos avisos desligado. A senha foi apagada.');
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Espera {f} n={3} />
{#if f.v}{const v = $derived(f.v!)}
  <article>
    <div class="cresce"><h2>Correio dos avisos</h2><p>Leva o convite da equipe, a troca de senha e o alerta para quem cuida do sistema. Nunca leva nada de paciente.</p>
      <p class="como">{#if v.ligado}Ligado{v.remetente ? `, sai como ${v.remetente}` : ''}{v.servidor ? `, por ${v.servidor}` : ''}{v.final ? `. A senha termina em ${v.final}` : ''}{v.mudou_em ? `. Mudou ${ha(v.mudou_em)}` : ''}.{:else}Desligado. Convite e alerta ficam só na tela.{/if}</p></div>
    {#if posso('equipe')}<button class={['bt', { tinta: !v.ligado }]} onclick={abre}>{v.ligado ? 'Trocar' : 'Ligar'}</button>{/if}
  </article>
  <p class="apoio">Receber com baixa automática fica para depois: a instituição ainda não foi escolhida.</p>
{/if}
{#if de}<Pop capa="aviso" titulo="Correio dos avisos" {de} largura={400} onfecha={() => (de = null)}>{#snippet children(fecha)}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(true, fecha); }}><label class="campo"><span>De que endereço sai</span><input class="entrada" type="email" required maxlength="200" placeholder="avisos@exemplo.com" data-foco bind:value={remetente} /></label><div class="par"><label class="campo"><span>Servidor</span><input class="entrada" required maxlength="200" placeholder="smtp.exemplo.com" autocapitalize="off" spellcheck="false" bind:value={servidor} /></label><label class="campo"><span>Porta</span><input class="entrada" type="number" min="1" max="65535" required bind:value={porta} /></label></div><label class="campo"><span>Usuário</span><input class="entrada" required maxlength="200" autocomplete="off" bind:value={usuario} /></label><label class="campo"><span>Senha do serviço</span><input class="entrada" type="password" autocomplete="off" required={!f.v!.final} maxlength="400" bind:value={segredo} /><small>{f.v!.final ? `Em branco, fica a que termina em ${f.v!.final}.` : 'Fica cifrada e não volta para a tela.'}</small></label>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<button class="bt tinta todo" disabled={indo}>{f.v!.ligado ? 'Guardar' : 'Ligar'}</button>{#if f.v!.ligado}<button type="button" class="bt critico todo" disabled={indo} onclick={() => guarda(false, fecha)}>Desligar e apagar a senha</button>{/if}</form>{/snippet}</Pop>{/if}

<style>
  article {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 16px;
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
  article p {
    max-width: 58ch;
    margin-top: 4px;
    color: var(--tinta-2);
  }
  article .como {
    margin-top: 12px;
    color: var(--tinta);
  }
  article > .cresce {
    min-width: 240px;
  }
  .par {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 100px;
    gap: 12px;
  }
</style>
