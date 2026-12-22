<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, duracao, partes } from '../nucleo/tempo';
  import type { Espera, Id } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { agenda } from './estado.svelte';

  /** `cabe` filtra quem serve para um buraco: mostra só essas pessoas e marca direto nele. */
  interface Props { de: Origem; cabe?: { nome: string; ids: Id[]; marca: (e: Espera) => void } | null; onfecha: () => void; onacha: (e: Espera) => void }
  const { de, cabe = null, onfecha, onacha }: Props = $props();
  const edita = $derived(sessao.pode('EditarAgenda'));
  const lista = $derived(cabe ? agenda.espera.filter((e) => cabe.ids.includes(e.id)) : agenda.espera);
  let novo = $state(false);
  let paciente = $state<{ id: Id; nome: string } | null>(null);
  let prof = $state('');
  let tipo = $state('');
  let pref = $state('');
  let erro = $state('');

  async function poe(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const t = tipo || agenda.tipos[0]?.id;
    if (!paciente || !t) return void (erro = 'Escolha quem vai esperar.');
    const x = await agenda.poeNaEspera({ paciente, profissional_id: prof || null, tipo_id: t, preferencia: pref.trim() || null });
    if (x) return void (erro = x.message);
    novo = false;
    paciente = null;
    pref = erro = '';
  }
</script>

<Pop titulo={cabe ? cabe.nome : 'Lista de espera'} sub={novo ? 'Quem vai esperar e para quê.' : lista.length ? 'Quem espera há mais tempo primeiro.' : ''} {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    {#if novo}
      <form class="pilha" onsubmit={poe}>
        <AchaPaciente foco onescolhe={(p) => (paciente = p && { id: p.id, nome: p.nome_social ?? p.nome })} />
        <label class="campo"><span>Tipo</span><select class="entrada" bind:value={tipo}>{#each agenda.tipos as t, i (t.id)}<option value={i ? t.id : ''}>{t.nome}</option>{/each}</select></label>
        <label class="campo"><span>Com quem</span><select class="entrada" bind:value={prof}><option value="">Qualquer pessoa</option>{#each agenda.profissionais as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>
        <label class="campo"><span>O que prefere</span><input class="entrada" maxlength="200" placeholder="De manhã, menos quinta" bind:value={pref} /></label>
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha"><button type="button" class="bt cresce" onclick={() => (novo = false)}>Voltar</button><button class="bt tinta cresce">Pôr na lista</button></div>
      </form>
    {:else}
      <ul>
        {#each lista as e, i (e.id)}
          <li class="sobe" style:--i={i}>
            <div class="cresce">
              <h3><Pessoa id={e.paciente.id} nome={e.paciente.nome} /></h3>
              <p class="miudo">{agenda.nomeTipo(e.tipo_id)} de {duracao(agenda.duracaoDe(e.profissional_id ?? '', e.tipo_id))}, {agenda.prof(e.profissional_id)?.curto ?? 'qualquer pessoa'}. Desde {diaCurto(partes(e.criado_em, sessao.fuso).dia)}.</p>
              {#if e.preferencia}<p class="pref">{e.preferencia}</p>{/if}
            </div>
            {#if edita}
              <button class="bt" onclick={() => { const faz = cabe?.marca ?? onacha; fecha(); setTimeout(() => faz(e), 150); }}>{cabe ? 'Marcar aqui' : 'Achar horário'}</button>
              {#if !cabe}<button class="bt solto so" aria-label="Tirar {e.paciente.nome} da lista" onclick={() => agenda.tiraDaEspera(e)}><Icone nome="x" t={18} /></button>{/if}
            {/if}
          </li>
        {:else}<li class="apoio">Ninguém esperando por horário.</li>{/each}
      </ul>
      {#if edita && !cabe}<button class="bt todo" onclick={() => (novo = true)}><Icone nome="mais" t={18} />Pôr alguém na lista</button>{/if}
    {/if}
  {/snippet}
</Pop>

<style>
  ul {
    margin-bottom: 14px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 0;
    border-bottom: 1px solid var(--linha);
  }
  .pref {
    margin-top: 2px;
    font-size: 13.5px;
    font-weight: 500;
    color: var(--link);
  }
  .bt {
    flex: none;
    padding-inline: 13px;
    font-size: 14px;
  }
  .so {
    margin-right: -10px;
  }
</style>
