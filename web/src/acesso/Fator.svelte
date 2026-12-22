<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, ErroApi, pede, recado } from '../nucleo/api';
  import Desenho from './Desenho.svelte';
  import Reservas from './Reservas.svelte';
  import Seis from './Seis.svelte';
  import type { Falta, Qr } from './tipos';

  /** A segunda chave da porta, igual na clínica e na plataforma. Carrega só quando a senha pede. */
  interface Props {
    veio: Falta;
    base: '/entrar' | '/plataforma/entrar';
    /** De quem são os códigos de reserva, para o papel que a pessoa leva. */
    de: string;
    confia?: boolean;
    onpassou: () => Promise<void>;
    onvolta: (recado?: string) => void;
  }
  const { veio, base, de, confia = false, onpassou, onvolta }: Props = $props();
  // svelte-ignore state_referenced_locally
  let resta = $state(veio.segundos);
  let espera = $state(0);
  let erro = $state('');
  let indo = $state(false);
  let confiar = $state(false);
  let desenho = $state.raw<Qr | null>(null);
  let reservas = $state.raw<string[] | null>(null);
  onMount(() => {
    const fim = Date.now() + veio.segundos * 1000;
    const t = setInterval(() => {
      if (espera) espera--;
      if (reservas) return;
      resta = Math.max(0, Math.round((fim - Date.now()) / 1000));
      if (!resta) onvolta('Passaram 5 minutos. Escreva a senha de novo.');
    }, 1000);
    if (veio.falta === 'ligar') pede<Qr>('POST', `${base}/ligar`, { passe: veio.passe }, { publica: true }).then((d) => (desenho = d), (e: unknown) => (ehErro(e, 'passe_vencido') ? onvolta(recado(e)) : (erro = recado(e))));
    return () => clearInterval(t);
  });
  async function manda(codigo: string): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = await pede<{ reservas: string[] | null }>('POST', `${base}/codigo`, { passe: veio.passe, codigo, ...(confia && { confiar }) }, { publica: true });
      if (r.reservas) reservas = r.reservas;
      else await onpassou();
    } catch (e) {
      if (ehErro(e, 'passe_vencido')) return onvolta(recado(e));
      if (e instanceof ErroApi && e.codigo === 'muitas_tentativas') espera = Math.max(5, e.segundos);
      else erro = recado(e);
    }
    indo = false;
  }
  const relogio = (s: number): string => (s >= 60 ? `${Math.floor(s / 60)} min${s % 60 ? ` ${s % 60} s` : ''}` : `${s} s`);
</script>

<div class="pilha sobe">
  {#if reservas}<h2>Pronto. Agora, a chave reserva.</h2><Reservas codigos={reservas} {de} acao="Guardei, pode entrar" onpronto={() => void onpassou()} />
  {:else}
    {#if veio.falta === 'ligar'}
      <div><h2>Mais uma chave</h2><p class="apoio">O seu acesso pede a senha e um código do celular. Você liga uma vez, em um minuto.</p></div>
      <p class="passo"><b>1</b>No celular, abra um aplicativo de códigos. Google Authenticator, Microsoft Authenticator e o do iPhone servem.</p>
      <p class="passo"><b>2</b>Aponte a câmera para o desenho.</p>
      {#if desenho}<Desenho {...desenho} />{/if}
      <p class="passo"><b>3</b>Escreva os números que aparecerem.</p>
    {:else}<div><h2>Agora, o código do celular</h2><p class="apoio">Abra o aplicativo de códigos e procure {de.split(',')[0]}.</p></div>{/if}
    {#if espera}<p class="pausa" role="alert">Muitas tentativas. Tente de novo em {relogio(espera)}.</p>
    {:else}<Seis {indo} {erro} reserva={veio.falta === 'codigo'} acao="Entrar" onmanda={manda} />{/if}
    {#if confia}<label class="confia"><input type="checkbox" bind:checked={confiar} /><span>Não pedir neste aparelho por 30 dias<small>Só no seu. Nunca no computador do balcão.</small></span></label>{/if}
    <div class="linha larga"><button type="button" class="bt solto volta" onclick={() => onvolta()}>Voltar</button>{#if resta < 60}<span class="apoio">{resta} s para terminar</span>{/if}</div>
  {/if}
</div>

<style>
  h2 {
    font-size: 20px;
  }
  .passo {
    display: flex;
    gap: 12px;
  }
  .passo b {
    display: grid;
    place-items: center;
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: var(--suave);
    color: var(--link);
    font-size: 13px;
  }
  .confia {
    display: flex;
    gap: 12px;
    min-height: var(--alvo);
    align-items: center;
    font-weight: 500;
  }
  .confia input {
    flex: none;
    width: 22px;
    height: 22px;
    accent-color: var(--tinta);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-weight: 400;
    font-size: 13px;
  }
  .volta {
    margin-left: -18px;
  }
  .pausa {
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
</style>
