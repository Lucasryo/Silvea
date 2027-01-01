<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { presa } from '../nucleo/presa.svelte';
  import { prova } from '../nucleo/prova.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Instante } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';

  /**
   * Dizer que é você por um meio que já era seu: o PIN antigo, o e-mail confirmado ou a segunda chave. Sem nenhum, uma
   * espera com aviso a todos, para ninguém ficar trancado nem se passar por outra pessoa em silêncio.
   */
  type Meio = 'pin' | 'email' | 'fator';
  interface Estado { falta: boolean; por: string | null; libera_em: Instante | null; livre: boolean; provada: boolean; pin: boolean; correio: boolean; espera_horas: number; email: string | null; fator: boolean }
  const { de, depois, onfecha }: { de: Origem | null; depois?: (() => void) | undefined; onfecha: () => void } = $props();
  let v = $state.raw<Estado | null>(null);
  let meio = $state<Meio | null>(null);
  let sem = $state(false);
  let codigo = $state('');
  let erro = $state('');
  let indo = $state(false);
  let campo = $state<HTMLInputElement>();
  const pausa = presa();
  const olha = (): Promise<void> => le<Estado>('/eu/prova').then((r) => void ((v = r), (erro = '')), (e: unknown) => void (erro = recado(e)));
  onMount(() => void olha());
  const meios = $derived(v ? ([['pin', v.pin, 'O PIN que você já usava', 'Só os números, uma vez.'], ['email', v.correio && Boolean(v.email), 'Um código no seu e-mail', `Vai para ${v.email ?? ''}.`], ['fator', v.fator, 'A segunda chave', 'O código do aplicativo no celular, ou um de reserva.']] as const).filter((m) => m[1]) : []);
  const ate = (i: Instante): string => `${diaFalado(partes(new Date(i).getTime(), sessao.fuso).dia, partes(Date.now(), sessao.fuso).dia)}, às ${horaDe(i, sessao.fuso)}`;
  async function escolhe(m: Meio): Promise<void> {
    meio = m;
    codigo = erro = '';
    if (m === 'email') {
      try {
        await pede('POST', '/eu/email/codigo');
      } catch (e) {
        if (!pausa.pega(e)) erro = recado(e);
      }
    }
    await tick();
    campo?.focus();
  }
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (indo || !codigo.trim() || pausa.falta) return;
    indo = true;
    erro = '';
    try {
      await pede('POST', '/eu/prova', { [meio!]: codigo.trim() }, { repete: false });
      if (sessao.eu) sessao.eu = { ...sessao.eu, prova: null };
      prova.fim(true);
      const segue = depois;
      fecha();
      if (segue) segue();
      else festa.mostra('É você', 'O prontuário abriu, e você já pode assinar.');
    } catch (x) {
      if (!pausa.pega(x)) erro = recado(x);
      codigo = '';
      campo?.focus();
    }
    indo = false;
  }
  async function espera(): Promise<void> {
    indo = true;
    try {
      const r = await pede<{ libera_em: Instante }>('POST', '/eu/prova/esperar');
      v = { ...v!, libera_em: r.libera_em };
      if (sessao.eu) sessao.eu = { ...sessao.eu, prova: 'espera' };
      sem = false;
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="assina" titulo="Confirme que é você" sub={v?.por ? `${v.por} deu a sua senha. Ela abre a agenda e o cadastro. O prontuário espera você.` : 'Por um meio que já era seu.'} de={de ?? undefined} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if !v}{#if !erro}<Osso n={3} />{/if}
      {:else if v.livre && depois}<p>A espera terminou. Já dá para escolher um PIN novo.</p><button class="bt tinta todo" data-foco onclick={() => { const segue = depois!; fecha(); segue(); }}>Escolher o PIN</button>
      {:else if meio}
        <form class="pilha" onsubmit={(e) => manda(e, fecha)}>
          <label class="campo"><span>{meio === 'pin' ? 'PIN antigo' : meio === 'email' ? `Código que chegou em ${v.email}` : 'Código do aplicativo ou de reserva'}</span>
            <input bind:this={campo} class="entrada largo" type={meio === 'pin' ? 'password' : 'text'} inputmode={meio === 'fator' ? 'text' : 'numeric'} autocomplete={meio === 'pin' ? 'off' : 'one-time-code'} maxlength={meio === 'pin' ? 6 : 20} bind:value={codigo} aria-invalid={Boolean(erro)} /></label>
          <button class="bt tinta todo" disabled={indo || !codigo.trim() || pausa.falta > 0}>{indo ? 'Conferindo' : 'Confirmar'}</button>
          <button type="button" class="bt solto" onclick={() => { meio = null; erro = ''; }}>Usar outro meio</button>
        </form>
      {:else if sem}
        <ul class="efeito"><li>Você espera {v.espera_horas} horas. {v.falta ? 'A agenda e o cadastro continuam abertos, e o prontuário não.' : 'Atender, agendar e escrever continuam normais.'}</li><li>Você, a gerência e todos que atendem recebem um aviso, para ninguém fazer isso no seu lugar.</li><li>Depois, você escolhe um PIN novo e volta a assinar.</li></ul>
        <button class="bt tinta todo" data-foco disabled={indo} onclick={espera}>Começar a espera</button>
        <button class="bt solto" onclick={() => (sem = false)}>Voltar</button>
      {:else}
        {#if v.libera_em && !v.livre}<p class="nota surge"><b>O seu pedido está esperando.</b> Vale a partir de {ate(v.libera_em)}. Se lembrar de um destes, é na hora.</p>
        {:else if v.livre}<p class="nota">A espera terminou. Escolha um PIN novo em Minha conta.</p>{/if}
        {#if meios.length}<div class="meios">{#each meios as [m, , t, d], i (m)}<button class="sobe" style:--i={i} data-foco={i === 0 || undefined} onclick={() => escolhe(m)}><b>{t}</b><small>{d}</small></button>{/each}</div>{/if}
        {#if !v.libera_em}<button class="bt solto" onclick={() => (sem = true)}>{meios.length > 1 ? 'Não tenho nenhum destes' : meios.length ? 'Não consigo assim' : 'Ver como confirmar'}</button>{/if}
      {/if}
      {#if pausa.falta || erro}<p class="erro" role="alert">{pausa.falta ? `Muitas tentativas. Espere ${pausa.diz}.` : erro}{#if !v}&nbsp;<button class="bt link" onclick={olha}>Tentar de novo</button>{/if}</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .meios {
    display: grid;
    gap: 8px;
  }
  .meios button {
    min-height: 56px;
    padding: 9px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    text-align: left;
    transition: border-color 180ms var(--curva), background 180ms var(--curva);
  }
  .meios button:hover {
    border-color: var(--cor);
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .nota {
    padding: 11px 13px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .largo {
    letter-spacing: 0.2em;
  }
  .efeito {
    display: grid;
    gap: 8px;
    padding-left: 18px;
    list-style: disc;
  }
</style>
