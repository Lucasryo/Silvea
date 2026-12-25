<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, duracao, partes } from '../nucleo/tempo';
  import type { Espera, Id } from '../nucleo/tipos';
  import AchaPaciente from '../pecas/AchaPaciente.svelte';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { agenda, type Quando } from './estado.svelte';
  import CampoQuando from './Quando.svelte';
  import { falaQuando } from './vaga';

  /** `cabe` filtra quem serve para um buraco: mostra só essas pessoas e marca direto nele. */
  interface Props { de: Origem; cabe?: { nome: string; ids: Id[]; marca: (e: Espera) => void } | null; /** Marcar neste buraco alguém que não está na lista. */ outro?: () => void; onfecha: () => void; onacha: (e: Espera) => void }
  const { de, cabe = null, outro, onfecha, onacha }: Props = $props();
  const edita = $derived(sessao.pode('EditarAgenda'));
  const lista = $derived(cabe ? agenda.espera.filter((e) => cabe.ids.includes(e.id)) : agenda.espera);
  let novo = $state(false);
  let paciente = $state<{ id: Id; nome: string } | null>(null);
  let prof = $state('');
  let tipo = $state('');
  const LIVRE: Quando = { dias: null, periodos: null, aviso_min: null, preferencia: null };
  let quando = $state.raw<Quando>(LIVRE);
  /** Quem já está na lista e mudou de ideia sobre quando pode. */
  let muda = $state.raw<Espera | null>(null);
  let erro = $state('');

  async function poe(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const t = tipo || agenda.tipos[0]?.id;
    if (!muda && (!paciente || !t)) return void (erro = 'Escolha quem vai esperar.');
    const q = { ...quando, preferencia: quando.preferencia?.trim() || null, profissional_id: prof || null };
    const x = muda ? await agenda.mudaEspera(muda, q) : await agenda.poeNaEspera({ paciente: paciente!, tipo_id: t!, ...q });
    if (x) return void (erro = x.message);
    volta();
  }
  function volta(): void {
    novo = false;
    muda = paciente = null;
    quando = LIVRE;
    prof = erro = '';
  }
  function edit(e: Espera): void {
    muda = e;
    prof = e.profissional_id ?? '';
    quando = { dias: e.dias ?? null, periodos: e.periodos ?? null, aviso_min: e.aviso_min ?? null, preferencia: e.preferencia };
  }
</script>

<Pop titulo={cabe ? cabe.nome : 'Lista de espera'} sub={muda ? `${muda.paciente.nome}: quando pode vir.` : novo ? 'Quem vai esperar e para quê.' : lista.length ? 'Quem espera há mais tempo primeiro.' : ''} {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    {#if novo || muda}
      <form class="pilha" onsubmit={poe}>
        {#if !muda}<AchaPaciente foco onescolhe={(p) => (paciente = p && { id: p.id, nome: p.nome_social ?? p.nome })} />
        <label class="campo"><span>Tipo</span><select class="entrada" bind:value={tipo}>{#each agenda.tipos as t, i (t.id)}<option value={i ? t.id : ''}>{t.nome}</option>{/each}</select></label>{/if}
        <label class="campo"><span>Com quem</span><select class="entrada" bind:value={prof}><option value="">Qualquer pessoa</option>{#each agenda.profissionais as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>
        <CampoQuando bind:v={quando} />
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha"><button type="button" class="bt cresce" onclick={volta}>Voltar</button><button class="bt tinta cresce">{muda ? 'Guardar' : 'Pôr na lista'}</button></div>
      </form>
    {:else}
      <ul>
        {#each lista as e, i (e.id)}
          <li class="sobe" style:--i={i}>
            <div class="cresce">
              <h3><Pessoa id={e.paciente.id} nome={e.paciente.nome} /></h3>
              <p class="miudo">{agenda.nomeTipo(e.tipo_id)} de {duracao(agenda.duracaoDe(e.profissional_id ?? '', e.tipo_id))}, {agenda.prof(e.profissional_id)?.curto ?? 'qualquer pessoa'}. Desde {diaCurto(partes(e.criado_em, sessao.fuso).dia)}.</p>
              {#if edita && !cabe}<button class="pref" onclick={() => edit(e)}>{alta([falaQuando(e), e.preferencia].filter(Boolean).join('. ')) || 'Dizer quando pode vir'}</button>
              {:else if falaQuando(e) || e.preferencia}<p class="pref">{alta([falaQuando(e), e.preferencia].filter(Boolean).join('. '))}</p>{/if}
            </div>
            {#if edita}
              <button class="bt" onclick={() => { const faz = cabe?.marca ?? onacha; fecha(); setTimeout(() => faz(e), 150); }}>{cabe ? 'Marcar aqui' : 'Achar horário'}</button>
              {#if !cabe}<button class="bt solto so" aria-label="Tirar {e.paciente.nome} da lista" onclick={() => agenda.tiraDaEspera(e)}><Icone nome="x" /></button>{/if}
            {/if}
          </li>
        {:else}<li class="apoio">{cabe ? 'Ninguém da espera pode neste horário.' : 'Ninguém esperando por horário.'}</li>{/each}
      </ul>
      {#if outro && edita}<button class="bt todo" onclick={() => { fecha(); setTimeout(outro, 150); }}>Marcar outra pessoa</button>{/if}
      {#if edita && !cabe}<button class="bt todo" onclick={() => (novo = true)}>Pôr alguém na lista</button>{/if}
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
    position: relative;
    margin-top: 2px;
    text-align: left;
    font-size: 13px;
    font-weight: 500;
    color: var(--link);
  }
  button.pref::after {
    content: '';
    position: absolute;
    inset: 50% 0 auto;
    height: var(--alvo);
    transform: translateY(-50%);
  }
  @media (pointer: coarse) {
    button.pref {
      min-height: 44px;
      margin-block: 0 -8px;
    }
  }
  .bt {
    flex: none;
    padding-inline: 13px;
    font-size: 13px;
  }
  .so {
    margin-right: -10px;
  }
</style>
