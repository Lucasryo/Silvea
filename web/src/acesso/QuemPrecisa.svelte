<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import Chave from '../modulos/Chave.svelte';
  import { CARGOS } from '../modulos/regra';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista, plural } from '../nucleo/texto';
  import { DIZ_CARGO } from './permissoes';
  import type { QuemLiga } from './tipos';

  /** De quais cargos a clínica exige a segunda chave. Vale na próxima entrada de cada um. */
  let r = $state.raw<QuemLiga | null>(null);
  let indo = $state(false);
  const manda = $derived(sessao.eu?.usuario.cargo === 'Gerencia');
  const busca = (): Promise<void> => le<QuemLiga>('/acessos/fator').then((x) => void (r = x), () => {});
  onMount(() => void busca());
  async function troca(cargos: string[]): Promise<void> {
    const antes = r!.cargos;
    indo = true;
    try {
      r = await pede<QuemLiga>('PUT', '/acessos/fator', { versao: r!.versao, cargos });
      avisos.mostra(cargos.length ? `A segunda chave é pedida para ${lista(cargos.map((c) => CARGOS.find((x) => x.v === c)!.t.toLowerCase()))}.` : 'A segunda chave voltou a ser escolha de cada um.', () => void troca(antes));
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await busca();
    }
    indo = false;
  }
</script>

{#if r}
  <Grupo titulo="Quem precisa da segunda chave">
    {#each CARGOS as c (c.v)}
      {const on = $derived(r.cargos.includes(c.v))}
      <Item nome={c.t} diz={DIZ_CARGO[c.v]}>{#if manda}<Chave nome="Pedir a segunda chave para {c.t}" {on} espera={indo} onmuda={() => { if (!indo) void troca(on ? r!.cargos.filter((x) => x !== c.v) : [...r!.cargos, c.v]); }} />{:else}<span class={['etiqueta', { feito: on }]}>{on ? 'Pede' : 'Não pede'}</span>{/if}</Item>
    {/each}
  </Grupo>
  <p class="apoio">Além da senha, um código do celular. Vale na próxima vez que a pessoa entrar{manda ? '' : ', e só a gerência muda'}. {#if r.cargos.length}{r.faltam_ligar ? `${plural(r.faltam_ligar, 'pessoa ainda vai ligar', 'pessoas ainda vão ligar')}, com ajuda na própria entrada.` : 'Todos já ligaram.'}{/if}</p>
{/if}

<style>
  p {
    margin-top: 12px;
  }
</style>
