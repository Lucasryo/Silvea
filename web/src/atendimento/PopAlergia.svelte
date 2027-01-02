<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { NAO_CONHECO, naoTem, semAlergia } from './alergia';
  import AlergiaDita from './AlergiaDita.svelte';
  import type { Alergia, AlergiaEscrita, Gravidade, Id, Negada, Perguntada } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';

  /** Ver, registrar e retirar alergia. Retirar pede motivo: a receita depende disto. */
  interface Props { paciente: Id; alergias: Alergia[]; perguntada?: Perguntada | null; substancia?: string; /** De quem é, para perguntar pelo nome. */ nome?: string; /** As que outro texto diz e a ficha não tem. */ escritas?: AlergiaEscrita[] | undefined; negada?: Negada | null | undefined; de: Origem; leitura: boolean; onfecha: () => void; onmuda: () => Promise<void> }
  const { paciente, alergias, perguntada = null, substancia = '', nome = '', escritas, negada, de, leitura, onfecha, onmuda }: Props = $props();
  // svelte-ignore state_referenced_locally
  let nova = $state(Boolean(substancia) || (!alergias.length && !perguntada && !leitura && !escritas?.length));
  // svelte-ignore state_referenced_locally
  let sub = $state(substancia);
  let reacao = $state('');
  let gravidade = $state<Gravidade>('desconhecida');
  let tirando = $state<Alergia | null>(null);
  let motivo = $state('');
  let erro = $state('');
  let indo = $state(false);
  const NOME: Record<Gravidade, string> = { leve: 'Leve', moderada: 'Moderada', grave: 'Grave', desconhecida: 'Não sei' };

  async function faz(f: () => Promise<unknown>, diz: string, fecha: () => void): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await f();
      await onmuda();
      fecha();
      avisos.mostra(diz);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo="Alergias" sub={alergias.length ? pal.receita ? 'O aviso aparece na receita antes de assinar.' : `Aparece no alto da ficha e da ${pal.ato}.` : perguntada ? naoTem(perguntada) : `${semAlergia(null, Boolean(escritas?.length), negada)}.`} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if tirando}
        <form class="pilha" onsubmit={(e) => { e.preventDefault(); const t = tirando!; void faz(() => pede('POST', `/pacientes/${paciente}/alergias/${t.id}/retirar`, { motivo: motivo.trim() }), `Alergia a ${t.substancia.toLowerCase()} retirada`, fecha); }}>
          <label class="campo"><span>Por que retirar {tirando.substancia}?</span><input class="entrada" bind:value={motivo} data-foco placeholder="Teste negativo, engano" maxlength="300" /></label>
          <div class="linha"><button type="button" class="bt cresce" onclick={() => (tirando = null)}>Voltar</button><button class="bt critico cresce" disabled={motivo.trim().length < 3 || indo}>Retirar</button></div>
        </form>
      {:else}
        {#if escritas?.length}<AlergiaDita {paciente} nome={nome || pal.dono} {escritas} {onmuda} />{/if}
        {#each alergias as a, i (a.id)}
          <div class="al linha sobe" style:--i={i}>
            <span class="cresce"><b>{a.substancia}</b><small>{[a.reacao, a.gravidade === 'desconhecida' ? '' : NOME[a.gravidade].toLowerCase()].filter(Boolean).join(', ') || 'reação não informada'}{a.trazida && !a.conferida ? '. Veio do sistema antigo, confira' : ''}</small>{#if pal.receita && a.conhecida === false}<small class="olhe">{NAO_CONHECO}. A receita não avisa por este nome.</small>{/if}</span>
            {#if !leitura && a.trazida && !a.conferida}<button class="bt" disabled={indo} onclick={() => void faz(() => pede('POST', `/alergias/${a.id}/conferir`, { conferido: true }, { repete: true }), `Alergia a ${a.substancia.toLowerCase()} conferida`, fecha)}>Conferi</button>{/if}
            {#if !leitura}<button class="bt so solto" aria-label="Retirar {a.substancia}" onclick={() => (tirando = a)}><Icone nome="lixo" /></button>{/if}
          </div>
        {/each}
        {#if !alergias.length && !leitura && !substancia}
          <button class="bt todo" disabled={indo} onclick={() => void faz(() => pede('POST', `/pacientes/${paciente}/alergias/nenhuma`), 'Guardado: perguntei, e não tem alergia', fecha)}>{perguntada ? 'Perguntei de novo, e não tem' : 'Perguntei, e não tem'}</button>
        {/if}
        {#if nova}
          <form class="pilha" onsubmit={(e) => { e.preventDefault(); void faz(() => pede('POST', `/pacientes/${paciente}/alergias`, { id: uuid7(), substancia: sub.trim(), reacao: reacao.trim() || null, gravidade }, { repete: true }), `Alergia a ${sub.trim().toLowerCase()} registrada`, fecha); }}>
            <label class="campo"><span>A que</span><input class="entrada" bind:value={sub} data-foco={!substancia || undefined} placeholder="Penicilina, dipirona, látex" maxlength="120" /></label>
            <label class="campo"><span>O que aconteceu</span><input class="entrada" bind:value={reacao} data-foco={substancia ? true : undefined} placeholder="Se a pessoa souber dizer" maxlength="200" /></label>
            <Segmento nome="Gravidade" cheio opcoes={(['leve', 'moderada', 'grave', 'desconhecida'] as const).map((v) => ({ v, t: NOME[v] }))} valor={gravidade} onmuda={(v) => (gravidade = v)} />
            <button class="bt tinta todo" disabled={sub.trim().length < 2 || indo}>Registrar</button>
          </form>
        {:else if !leitura}<button class="bt todo" onclick={() => (nova = true)}>{alergias.length ? 'Registrar outra' : 'Registrar uma alergia'}</button>{/if}
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .al {
    padding: 10px 6px 10px 16px;
    border-radius: var(--r);
    background: var(--critico-suave);
    color: var(--critico);
  }
  .al b {
    font-weight: 600;
  }
  .al small {
    display: block;
    font-size: 12.5px;
  }
  .al .olhe {
    margin-top: 2px;
    color: var(--tinta);
    font-weight: 500;
  }
</style>
