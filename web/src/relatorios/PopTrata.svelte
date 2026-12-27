<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Opiniao } from './tipos';
  /** Quem saiu insatisfeito recebe uma ligação, e o que foi combinado fica escrito. */
  const { o, de, onfecha, onmudou }: { o: Opiniao; de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  let texto = $state('');
  let erro = $state('');
  let indo = $state(false);
  const IDEIAS = ['Liguei e pedi desculpa.', 'Remarquei no melhor horário.', 'Não atendeu, tento amanhã.', 'Passei para quem atendeu.'];
  async function guarda(fecha: () => void): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', `/opinioes/${o.id}/tratar`, { versao: o.versao, tratamento: texto });
      festa.mostra('Resolvido com cuidado', o.paciente ? `${primeiro(o.paciente)} foi ouvido por você.` : 'Ficou registrado.');
      onmudou();
      fecha();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={o.paciente ? `O que foi feito com ${primeiro(o.paciente)}?` : 'O que foi feito?'} sub="Nota {o.nota}, com {o.profissional}{o.telefone ? `. Telefone ${o.telefone}` : ''}" largura={420} {de} {onfecha}>
  {#snippet children()}
    {#if o.texto}<blockquote>{o.texto}</blockquote>{/if}
    <label class="campo"><span>Em uma frase</span><textarea class="entrada" rows="3" maxlength="500" data-foco bind:value={texto}></textarea></label>
    <div class="ideias">{#each IDEIAS as i (i)}<button type="button" class="pilula" onclick={() => (texto = texto ? `${texto.trim()} ${i}` : i)}>{i.slice(0, -1)}</button>{/each}</div>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if texto.trim().length < 3 && !erro}<p class="miudo" role="status">Escreva o que foi feito, para guardar.</p>{/if}
  {/snippet}
  {#snippet pe(fecha)}<button class="bt tinta cresce" disabled={texto.trim().length < 3 || indo} onclick={() => guarda(fecha)}>Guardar</button>{/snippet}
</Pop>

<style>
  blockquote {
    margin: 0 0 16px;
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  textarea {
    resize: vertical;
  }
  .ideias {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  .erro {
    margin-top: 10px;
  }
</style>
