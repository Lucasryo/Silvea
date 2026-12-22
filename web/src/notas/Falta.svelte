<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { Falta } from './tipos';

  /** O que falta para emitir, cada linha com o botão que resolve. Quem não pode resolver lê a quem pedir. */
  const { falta, onabre }: { falta: Falta[]; onabre: (q: 'config' | 'certificado', de: Origem) => void } = $props();
  const configura = sessao.pode('ConfigurarFaturamento');
  const BOTAO: Record<string, string> = { respostas: 'Responder', certificado: 'Pôr o certificado', cnpj: 'Abrir a ficha', municipio: 'Abrir a ficha' };
  const pode = (f: Falta): boolean => (f.acao === 'ficha_da_clinica' ? sessao.pode('ConfigurarModulos') : f.o_que !== 'emissor' && configura);
  const abre = (f: Falta, e: Event): void => (f.acao === 'ficha_da_clinica' ? void rota.vai('/clinica') : onabre(f.o_que === 'certificado' ? 'certificado' : 'config', origemDe(e)));
</script>

<ul>
  {#each falta as f (f.o_que)}
    <li><Icone nome={f.o_que === 'emissor' ? 'relogio' : 'alerta'} t={17} /><span class="cresce">{f.o_que === 'emissor' ? 'O envio ao governo ainda não está ligado. As notas ganham número e esperam na fila.' : f.texto}{#if !pode(f) && f.o_que !== 'emissor'}<small>Peça a quem cuida da gerência.</small>{/if}</span>{#if pode(f)}<button class="bt" onclick={(e) => abre(f, e)}>{BOTAO[f.o_que]}</button>{/if}</li>
  {/each}
</ul>

<style>
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 52px;
    padding: 5px 0;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li > :global(svg) {
    flex: none;
    color: var(--atencao);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .bt {
    flex: none;
  }
</style>
