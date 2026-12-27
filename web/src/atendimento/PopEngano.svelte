<script lang="ts">
  import { abertas } from '../arcada/abertas';
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { ErroApi, le, pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Atendimento } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  /**
   * O prontuário aberto é o da pessoa errada. Antes de encerrar, tudo vai para a pessoa certa, e a tela diz o que
   * muda antes de mudar. Encerrado, o registro ganha a marca de que é engano e sai da história, sem mudar de pessoa.
   */
  interface Props { a: Atendimento; de: Origem; guarda: () => Promise<boolean>; onfecha: () => void; onmudou: () => Promise<void> }
  const { a, de, guarda, onfecha, onmudou }: Props = $props();
  interface Previa { pode: boolean; por_que_nao: string | null; versao: number | null; volta: string[] }
  const nome = $derived(a.paciente.nome_social ?? a.paciente.nome);
  let para = $state.raw<{ id: string; nome: string } | null>(null);
  let previa = $state.raw<Previa | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let motivo = $state('');
  /** O que a marca de engano tirou da ficha e o que ainda está nela. */
  let feito = $state.raw<string[]>([]);
  /** Quem está na clínica para esta pessoa atender: quase sempre é um deles. */
  const perto = $derived(agenda.doDia(sessao.hoje).filter((c) => c.profissional_id === a.profissional.id && c.paciente.id !== a.paciente.id && ['chegou', 'marcado', 'confirmado'].includes(c.situacao)).sort((x, y) => Number(y.situacao === 'chegou') - Number(x.situacao === 'chegou') || (x.inicio < y.inicio ? -1 : 1)).slice(0, 3));
  async function escolhe(p: { id: string; nome: string } | null): Promise<void> {
    para = p;
    previa = null;
    erro = '';
    if (!p) return;
    try {
      // O que ainda não subiu vai junto: a prévia é do texto que está na tela.
      if (!(await guarda())) throw new ErroApi(0, 'sem_conexao', 'O texto ainda não foi salvo. Espere a conexão voltar.');
      if (!((await abertas.get(a.paciente.id)?.guardaTudo()) ?? true)) throw new ErroApi(0, 'sem_conexao', 'A arcada ainda não foi salva. Confira a boca e tente de novo.');
      const r = await le<Previa>(`/atendimentos/${a.id}/mover?paciente_id=${p.id}`);
      if (para === p) previa = r;
    } catch (e) {
      if (para === p) erro = recado(e);
    }
  }
  async function leva(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', `/atendimentos/${a.id}/mover`, { versao: previa!.versao, paciente_id: para!.id, motivo: `Aberto no prontuário ${pal.bicho ? 'do animal errado' : 'da pessoa errada'}` });
      await onmudou();
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#if a.situacao === 'aberto'}
  <Pop titulo="De quem é esta {pal.ato}?" sub="Aberta agora no prontuário de {nome}." {de} largura={420} {onfecha}>
    {#snippet children(fecha)}
      <div class="pilha">
        {#if para}
          <p class="linha"><Rosto nome={para.nome} t={36} /><b class="cresce corta">{para.nome}</b><button class="bt solto" disabled={indo} onclick={() => escolhe(null)}>Trocar</button></p>
          {#if previa?.pode}<ul class="muda" aria-label="O que muda">{#each previa.volta as x, i (x)}<li class="sobe" style:--i={i}>{x}</li>{/each}</ul>
            <button class="bt tinta todo" data-foco disabled={indo} onclick={() => leva(fecha)}>{indo ? 'Levando' : `Levar para ${para.nome}`}</button>
          {:else if previa}<p class="aviso">{previa.por_que_nao}</p>
          {:else if !erro}<p class="apoio" role="status">Conferindo o que muda</p>{/if}
        {:else}
          {#if perto.length}<div class="perto">{#each perto as c, i (c.id)}<button class="sobe" style:--i={i} onclick={() => escolhe(c.paciente)}><Rosto nome={c.paciente.nome} t={32} /><b class="cresce corta">{c.paciente.nome}</b><small>{c.situacao === 'chegou' ? pal.Espera : horaDe(c.inicio, sessao.fuso)}</small></button>{/each}</div>{/if}
          <AchaPaciente rotulo={pal.bicho ? 'Outro animal' : 'Outra pessoa'} escolhido={null} foco={!perto.length} onescolhe={(p) => p && void escolhe({ id: p.id, nome: p.nome_social ?? p.nome })} />
        {/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      </div>
    {/snippet}
  </Pop>
{:else}
  <Pop titulo="Registrado {pal.bicho ? 'no animal errado' : 'na pessoa errada'}" sub={feito.length ? 'Marcado. Veja o que mudou.' : `O texto fica guardado como está e sai da história de ${nome}, com as medidas, as marcas e as fotos dele.`} {de} largura={420} {onfecha}>
    {#snippet children(fecha)}
      <div class="pilha">
        {#if feito.length}<ul class="muda" aria-label="O que mudou">{#each feito as x, i (x)}<li class="sobe" style:--i={i}>{x}</li>{/each}</ul><button class="bt tinta todo" data-foco onclick={fecha}>Entendi</button>
        {:else}<label class="campo"><span>O que aconteceu?</span><input class="entrada" maxlength="300" data-foco placeholder="A {pal.ato} era de {pal.outra}" bind:value={motivo} /></label>
        <Pin acao="Marcar como engano" pronto={motivo.trim().length > 2} onassina={async (pin) => { const r = await pede<{ feito: string[] }>('POST', `/atendimentos/${a.id}/engano`, { versao: a.versao, pin, motivo: motivo.trim() }); void abertas.get(a.paciente.id)?.rele().catch(() => {}); feito = r.feito; await onmudou(); if (!feito.length) fecha(); }} />{/if}
      </div>
    {/snippet}
  </Pop>
{/if}

<style>
  .perto {
    display: grid;
    gap: 2px;
    margin: 0 -8px;
  }
  .perto button {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    padding: 4px 8px;
    border-radius: var(--r);
    text-align: left;
  }
  .perto button:hover {
    background: var(--nevoa);
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .muda {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .aviso {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
</style>
