<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { estadoDe } from './regra';
  import type { Conta, Linha, Parada } from './tipos';

  /** Um atendimento na conta do convênio: a senha, o valor e o que falta. */
  interface Props { c: Conta; l: Linha; parada: Parada; de: Origem; onfecha: () => void; onmudou: () => void }
  const { c, l, parada, de, onfecha, onmudou }: Props = $props();
  const pode = $derived(sessao.pode('LancarAtendimento') && parada !== 'pago');
  // svelte-ignore state_referenced_locally
  let senha = $state(c.senha ?? '');
  // svelte-ignore state_referenced_locally
  let valor = $state<number | null>(c.valor);
  let sai = $state(false);
  let porque = $state('');
  let erro = $state('');
  let indo = $state(false);
  const estado = $derived(estadoDe(c, parada, sessao.hoje));
  const mudou = $derived(senha.trim() !== (c.senha ?? '') || valor !== c.valor);
  async function grava(corpo: Record<string, unknown>, fecha: () => void, diz: string): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await pede('PATCH', `/producao/${c.id}`, { versao: c.versao, ...corpo });
      avisos.mostra(diz);
      fecha();
      onmudou();
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

<Pop titulo={c.paciente.nome} sub="{c.servico} com {c.profissional}, {diaCheio(c.dia)}" {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      <dl>
        <div><dt>{l.nome}</dt><dd>{reais(c.valor)}</dd></div>
        {#if estado.t}<div><dt>{parada === 'pago' ? 'Entrou em' : 'Prazo'}</dt><dd class={estado.tom}>{estado.t}</dd></div>{/if}
        {#if c.codigo}<div><dt>Código do serviço</dt><dd>{c.codigo}</dd></div>{/if}
        {#if c.papel}<div><dt>Vai junto</dt><dd>{c.papel}</dd></div>{/if}
        {#if c.enviada_em}<div><dt>Enviado em</dt><dd>{diaCheio(c.enviada_em)}{c.protocolo ? `, protocolo ${c.protocolo}` : ''}</dd></div>{/if}
        {#if !pode && c.senha}<div><dt>Senha</dt><dd>{c.senha}</dd></div>{/if}
      </dl>
      {#if sai}
        <form class="pilha sobe" onsubmit={(e) => { e.preventDefault(); void grava({ situacao: 'cancelado', explicacao: porque.trim() }, fecha, 'Saiu da conta do convênio'); }}>
          <label class="campo"><span>Por que tirar da conta?</span><input class="entrada" maxlength="200" data-foco bind:value={porque} /></label>
          <div class="linha"><button type="button" class="bt cresce" onclick={() => (sai = false)}>Voltar</button><button class="bt critico cresce" disabled={indo || porque.trim().length < 3}>Tirar da conta</button></div>
        </form>
      {:else if pode}
        <form class="pilha" onsubmit={(e) => { e.preventDefault(); if (mudou && valor) void grava({ senha: senha.trim() || null, ...(valor !== c.valor && { valor }) }, fecha, 'Guardado'); }}>
          <label class="campo"><span>Senha do convênio</span><input class="entrada" maxlength="40" autocomplete="off" data-foco={c.sem_senha || undefined} bind:value={senha} /></label>
          {#if parada === 'feito'}<CampoReais rotulo="Valor" {valor} onmuda={(x) => (valor = x)} />{/if}
          <button class="bt tinta todo" disabled={!mudou || !valor || indo}>Guardar</button>
        </form>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if !sai}<div class="linha">
        {#if sessao.pode('VerFichaPaciente')}<button class="bt solto cresce" onclick={() => { fecha(); rota.vai(`/pacientes/${c.paciente.id}`); }}>Abrir a ficha {pal.bicho ? 'do animal' : ''}</button>{/if}
        {#if pode && parada === 'feito'}<button class="bt solto cresce" onclick={() => (sai = true)}>Tirar da conta</button>{/if}
      </div>{/if}
      <Aconteceu alvo={c.id} vazio="Nasceu quando o atendimento acabou, e nada mudou desde então." />
    </div>
  {/snippet}
</Pop>

<style>
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: 14px;
    padding: 7px 0;
  }
  dl > div + div {
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd {
    text-align: right;
    font-weight: 550;
  }
  .atencao {
    color: var(--atencao);
  }
  .critico {
    color: var(--critico);
  }
  dd.critico {
    background: none;
  }
</style>
