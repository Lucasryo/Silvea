<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import Gota from '../pecas/Gota.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Escolhe from './Escolhe.svelte';
  import type { Alcance, Ias, Modo } from './ia';

  /**
   * Um programa quer entrar. Quem garante de quem ele é não é o nome que ele diz, é o endereço que a Silvea conferiu:
   * por isso o endereço aparece grande, ao lado do nome.
   */
  interface Pede { programa: { nome: string; casa: string; volta: string; so_aqui: boolean }; alcances: string[]; nao: string; torto: string | null }
  const VAI = ['client_id', 'redirect_uri', 'response_type', 'code_challenge', 'code_challenge_method', 'state', 'scope', 'resource'];
  const pedida = Object.fromEntries(VAI.flatMap((k) => (rota.parametros.has(k) ? [[k, rota.parametros.get(k)!]] : [])));
  const cuida = $derived(sessao.pode('GerenciarLigacoes') && sessao.tem('ia_ligada'));
  let p = $state.raw<Pede | null>(null);
  let modos = $state.raw<Ias['modos']>([]);
  let alcances = $state.raw<Alcance[]>([]);
  let erro = $state('');
  let foi = $state(false);
  let alcance = $state<string[]>([]);
  let modo = $state<Modo>('pede');
  let dias = $state<'30' | '90' | '365'>('90');
  async function olha(): Promise<void> {
    erro = '';
    try {
      const [q, l] = await Promise.all([le<Pede>(`/ligacoes/ia/entrada?${new URLSearchParams(pedida)}`), le<Ias>('/ligacoes/ia')]);
      modos = l.modos;
      alcances = l.alcances.filter((a) => q.alcances.includes(a.id));
      // Já vem marcado só o que serve a quase todo mundo. Cadastro, dinheiro e notas a pessoa escolhe.
      alcance = q.alcances.filter((a) => a.startsWith('agenda.'));
      p = q;
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void (cuida && pedida.client_id && olha()));
  async function aceita(pin: string): Promise<void> {
    const r = await pede<{ vai: string }>('POST', '/ligacoes/ia/entrada', { pedida, alcance, modo, dias: Number(dias), pin }, { repete: false });
    foi = true;
    location.href = r.vai;
  }
</script>

<div class="pagina">
  {#if !cuida}<Vazio titulo="Quem liga uma IA é a gerência" texto={sessao.tem('ia_ligada') ? 'Peça a quem cuida das ligações da clínica que entre aqui, no mesmo endereço.' : 'O recurso Ligar uma IA está desligado nesta clínica. Quem liga é a gerência, em Recursos.'} />
  {:else if !pedida.client_id}<Vazio titulo="Nada para ligar aqui" texto="Esta tela abre sozinha quando um programa pede para entrar."><a class="bt tinta" href="/ligacoes/ia" {@attach liga}>Ligar uma IA</a></Vazio>
  {:else if erro}<Vazio titulo="Este programa não entrou" texto={erro}><button class="bt" onclick={olha}>Tentar de novo</button></Vazio>
  {:else if !p}<Osso n={6} />
  {:else if foi}<div class="volta" role="status"><Gota t={40} /><p>Ligada. Voltando para {p.programa.nome}.</p></div>
  {:else}
    <header class="sobe"><h1>{p.programa.nome} quer entrar na {sessao.clinica?.nome}</h1>
      <dl><div><dt>Quem pede</dt><dd><b>{p.programa.casa}</b></dd></div><div><dt>Depois volta para</dt><dd><b>{p.programa.so_aqui ? 'Este computador' : p.programa.volta}</b></dd></div></dl>
      <p class="apoio">O nome é o que o programa diz de si. O endereço, a Silvea conferiu. Se não reconhece, não ligue.</p>
      {#if p.programa.so_aqui}<p class="so">Quem pede está instalado neste computador. Continue só se foi você que começou agora.</p>{/if}</header>
    {#if p.torto}<p class="erro" role="alert">{p.torto}</p><a class="bt" href={p.nao}>Voltar para {p.programa.nome}</a>
    {:else}<Escolhe {alcances} {modos} bind:alcance bind:modo bind:dias />
      <div class="fim"><Pin acao="Ligar {p.programa.nome}" pronto={alcance.length > 0} onassina={aceita} /><a class="bt todo" href={p.nao}>Não ligar</a><p class="apoio">Dá para desligar quando quiser, em Ligações. Vale na hora.</p></div>{/if}
  {/if}
</div>

<style>
  .pagina {
    display: grid;
    gap: 22px;
    align-content: start;
    max-width: 860px;
    margin-inline: auto;
  }
  header {
    display: grid;
    gap: 12px;
  }
  h1 {
    text-wrap: balance;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  dl div {
    padding: 12px 16px;
    box-shadow: 0 0 0 1px var(--linha);
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd b {
    font-size: 16px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .so {
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .fim {
    display: grid;
    gap: 10px;
    width: min(100%, 380px);
  }
  .volta {
    display: grid;
    justify-items: center;
    gap: 16px;
    padding: 80px 0;
  }
</style>
