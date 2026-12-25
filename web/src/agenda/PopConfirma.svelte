<script lang="ts">
  import { onMount } from 'svelte';
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { AgendaResposta, Compromisso, Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { confirmacoes, falaPedido, type Falta } from './confirmacoes.svelte';
  import { agenda } from './estado.svelte';
  import { pedeConfirmacao } from './pede';

  /**
   * A fila da confirmação: só o que falta, a mesma em todos os computadores. Quem a colega já chamou desce para
   * "esperando resposta", com quem pediu e quando. Passou da hora limite, sobe e pede uma decisão.
   */
  interface Props { de: Origem; dia: Dia; onfecha: () => void; onabre: (c: Compromisso) => void }
  const { de, dia, onfecha, onabre }: Props = $props();
  const FRENTE = 4;
  // svelte-ignore state_referenced_locally
  const ate = dia > somaDias(sessao.hoje, FRENTE) && dia <= somaDias(sessao.hoje, 14) ? dia : somaDias(sessao.hoje, FRENTE);
  $effect(() => confirmacoes.mostra(sessao.hoje, ate));
  // Confirmar um horário de outra semana precisa dele na memória.
  onMount(() => void le<AgendaResposta>(`/agenda?de=${sessao.hoje}&ate=${ate}`).then((r) => r.compromissos.forEach((c) => agenda.aplica(c)), () => {}));
  onMount(() => void confirmacoes.busca());

  const anda = $derived(sessao.pode('MovimentarFila') || sessao.pode('EditarAgenda'));
  // Confirmou agora mesmo: sai da fila na hora, sem esperar o servidor contar.
  const fila = $derived(confirmacoes.itens.filter((f) => { const c = agenda.comps.get(f.compromisso_id); return !c || c.situacao === 'marcado'; }));
  const passou = $derived(fila.filter((f) => f.passou));
  const pedir = $derived(fila.filter((f) => !f.passou && !f.ultimo));
  const esperando = $derived(fila.filter((f) => !f.passou && f.ultimo));
  const grupos = $derived([
    { t: 'Passou da hora limite', diz: 'Ligue uma última vez, ou solte o horário para outra pessoa.', v: passou },
    { t: 'Falta pedir', diz: '', v: pedir },
    { t: 'Já pedido, esperando resposta', diz: '', v: esperando },
  ].filter((g) => g.v.length));
  const chamados = $derived(fila.filter((f) => f.ultimo).length);
  const quando = (f: Falta): string => `${alta(diaFalado(partes(f.inicio, sessao.fuso).dia, sessao.hoje))} às ${horaDe(f.inicio, sessao.fuso)}, ${agenda.prof(f.profissional_id)?.curto ?? ''}`;
  const limite = (f: Falta): string => `até ${diaFalado(partes(f.ate, sessao.fuso).dia, sessao.hoje)} às ${horaDe(f.ate, sessao.fuso)}`;
  let indo = $state('');
  let aberta = $state('');
  async function com(f: Falta, faz: () => Promise<unknown>): Promise<void> {
    indo = f.compromisso_id;
    await faz();
    indo = '';
  }
</script>

<Pop titulo="Falta confirmar" sub={!confirmacoes.leu ? '' : fila.length ? `${plural(fila.length, 'pessoa', 'pessoas')} até ${diaFalado(ate, sessao.hoje)}. ${chamados ? `${plural(chamados, 'já foi chamada', 'já foram chamadas')}.` : 'Ninguém foi chamado ainda.'}` : ''} {de} tipo="centro" largura={600} {onfecha}>
  {#snippet children(fecha)}
    {#each grupos as g (g.t)}
      <section>
        <h3>{g.t}<span>{g.v.length}</span></h3>
        {#if g.diz}<p class="miudo">{g.diz}</p>{/if}
        <ul>
          {#each g.v as f, i (f.compromisso_id)}
            {const so = $derived(indo === f.compromisso_id)}
            <li class="sobe" style:--i={Math.min(i, 8)}>
              <div class="cresce quem">
                <b><Pessoa id={f.paciente.id} nome={f.paciente.nome} /></b>
                <small>{quando(f)}</small>
                {#if f.ultimo}<small class="memoria">{falaPedido(f.ultimo)}{f.quantos > 1 ? `. É a ${f.quantos}ª vez` : ''}.</small>{/if}
                <small>{f.aceita_mensagem ? '' : 'Não quer mensagem. '}{f.passou ? '' : `Espera a resposta ${limite(f)}.`}</small>
              </div>
              {#if anda}
                <div class="faz">
                  {#if f.telefone}<a class="bt" href="tel:{f.telefone.replace(/\D/g, '')}" onclick={() => (aberta = f.compromisso_id)}>Ligar</a>{/if}
                  {#if f.telefone && f.aceita_mensagem && !f.passou}<button class="bt" disabled={so} onclick={() => com(f, () => pedeConfirmacao({ id: f.compromisso_id, paciente: f.paciente, inicio: f.inicio }, f.telefone!, agenda.prof(f.profissional_id)?.curto ?? ''))}>{f.ultimo ? 'Mandar de novo' : 'Mandar mensagem'}</button>{/if}
                  <button class="bt" disabled={so} onclick={() => com(f, () => agenda.passa(f.compromisso_id, 'confirmado'))}>Confirmou</button>
                </div>
                {#if aberta === f.compromisso_id || f.passou}
                  <div class="faz mais sobe">
                    <button class="bt solto" disabled={so} onclick={() => com(f, () => confirmacoes.pediu(f.compromisso_id, 'ligacao', 'nao_atendeu'))}>Não atendeu</button>
                    <button class="bt solto" disabled={so} onclick={() => com(f, () => confirmacoes.pediu(f.compromisso_id, 'ligacao', 'vai_ver'))}>Vai ver e responde</button>
                    <button class="bt solto" onclick={() => { const c = agenda.comps.get(f.compromisso_id); if (c) { fecha(); setTimeout(() => onabre(c), 150); } }}>Não vem ou quer mudar</button>
                    {#if f.passou && sessao.pode('EditarAgenda')}<button class="bt solto" disabled={so} onclick={() => com(f, () => agenda.passa(f.compromisso_id, 'cancelado', { motivo: 'Não confirmou até a hora limite' }))}>Soltar o horário</button>{/if}
                  </div>
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {:else}<p class="apoio" role="status">{confirmacoes.leu ? `Todo mundo respondeu até ${diaFalado(ate, sessao.hoje)}.` : 'Juntando a fila'}</p>{/each}
  {/snippet}
</Pop>

<style>
  section + section {
    margin-top: 18px;
  }
  h3 {
    display: flex;
    justify-content: space-between;
    font-size: 13px;
    font-weight: 600;
  }
  h3 span {
    color: var(--tinta-3);
    font-weight: 500;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 12px 0;
    border-bottom: 1px solid var(--linha);
  }
  li:last-child {
    border: 0;
  }
  .quem {
    flex: 1 1 220px;
  }
  .quem b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .memoria {
    color: var(--tinta);
    font-weight: 500;
  }
  .faz {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .faz .bt {
    padding-inline: 12px;
    font-size: 13px;
  }
  .mais {
    flex-basis: 100%;
    margin: 0 -8px;
  }
  @media (max-width: 760px) {
    .faz:not(.mais) {
      flex-basis: 100%;
    }
    .faz:not(.mais) .bt {
      flex: 1 1 auto;
    }
  }
</style>
