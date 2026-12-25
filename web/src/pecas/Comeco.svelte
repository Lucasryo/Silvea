<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import AchaPaciente from './AchaPaciente.svelte';
  import Rosto from './Rosto.svelte';

  /** "Para quem é?": busca, e as pessoas de hoje já à mão. */
  interface Props { titulo: string; texto: string; erro?: string; onescolhe: (p: { id: string; nome: string }, compromisso_id: string | null) => void }
  const { titulo, texto, erro = '', onescolhe }: Props = $props();
  const ORDEM = ['atendimento', 'chegou', 'finalizado', 'confirmado', 'marcado'];
  const JA = { atendimento: 'Em atendimento agora', chegou: pal.Espera, finalizado: `${pal.Ato} encerrada` } as Record<string, string>;
  const meu = $derived(sessao.eu?.usuario.profissional_id);
  const deHoje = $derived(
    agenda
      .doDia(sessao.hoje)
      .filter((c) => (!meu || c.profissional_id === meu) && ORDEM.includes(c.situacao))
      .sort((a, b) => ORDEM.indexOf(a.situacao) - ORDEM.indexOf(b.situacao) || (a.inicio < b.inicio ? -1 : 1))
      .slice(0, 9),
  );
</script>

<div class="pagina comeco">
  <div><h1>{titulo}</h1><p class="apoio">{texto}</p></div>
  <div class="acha"><AchaPaciente rotulo={pal.Um} escolhido={null} onescolhe={(p) => p && onescolhe(p, null)} /></div>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if deHoje.length}
    <section>
      <h2>{meu ? `${pal.bicho ? 'Seus animais' : 'Suas pessoas'} de hoje` : 'Quem vem hoje'}</h2>
      <div class="grade">
        {#each deHoje as c, i (c.id)}
          <button class={['cartao carta linha sobe', { vivo: c.situacao === 'atendimento' }]} style:--i={i} onclick={() => onescolhe(c.paciente, c.id)}
            ><Rosto nome={c.paciente.nome} t={44} /><span class="cresce"><b class="corta">{c.paciente.nome}</b><small>{JA[c.situacao] ?? `Vem às ${horaDe(c.inicio, sessao.fuso)}`}</small></span></button
          >
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .comeco {
    display: grid;
    gap: 22px;
    max-width: 1000px;
  }
  .acha {
    max-width: 620px;
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 12px;
    margin-top: 12px;
  }
  .grade button {
    gap: 14px;
    min-height: 76px;
    padding: 12px 18px 12px 14px;
  }
  .vivo {
    border-color: var(--ambar);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  h1 {
    margin-bottom: 6px;
  }
</style>
