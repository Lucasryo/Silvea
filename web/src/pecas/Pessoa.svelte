<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaFalado, horaDe, idadeDe, partes } from '../nucleo/tempo';
  import { telefone } from '../pacientes/telefone';
  import Espia from './Espia.svelte';
  import { fichas } from './fichas.svelte';
  import Rosto from './Rosto.svelte';

  /** O nome de um paciente. Parar o mouse mostra a ficha. */
  const { id, nome }: { id: string; nome: string } = $props();
  const f = $derived(fichas.de(id));
  const vencido = $derived(Boolean(f?.convenio_validade && f.convenio_validade < sessao.hoje));
</script>

{#if sessao.pode('VerFichaPaciente')}
  <Espia onabre={() => fichas.busca(id)}>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <span class="nome" tabindex="0">{nome}</span>
    {#snippet cartao()}
      <div class="linha">
        <Rosto {nome} t={44} />
        <div class="cresce">
          <h3>{nome}</h3>
          <p class="apoio">{f ? idadeDe(f, sessao.hoje) || 'Sem nascimento na ficha' : 'Buscando a ficha'}</p>
        </div>
      </div>
      {#if f}
        <dl>
          {#if f.telefone}<div><dt>Telefone</dt><dd>{telefone(f.telefone)}</dd></div>{/if}
          <div>
            <dt>Convênio</dt>
            <dd class={{ erro: vencido }}>{f.convenio ?? 'Particular'}{vencido ? `, venceu em ${diaCheio(f.convenio_validade!)}` : ''}</dd>
          </div>
          <div>
            <dt>Próxima vez</dt>
            <dd>{f.proximo ? `${diaFalado(partes(f.proximo.inicio, sessao.fuso).dia, sessao.hoje)}, ${horaDe(f.proximo.inicio, sessao.fuso)}` : 'nada marcado'}</dd>
          </div>
        </dl>
      {/if}
    {/snippet}
  </Espia>
{:else}{nome}{/if}

<style>
  .nome {
    border-radius: 6px;
  }
  dl {
    display: grid;
    gap: 6px;
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--linha);
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: 14px;
  }
  dt {
    color: var(--tinta-3);
  }
  dd {
    text-align: right;
    font-weight: 500;
  }
</style>
