<script lang="ts">
  import type { Modulo } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { acha, barrado, breve, escolhido, faltam, fixo, funciona } from './regra';

  /** O que o módulo faz, com quem ele se liga e o que acontece ao desligar. */
  interface Props { m: Modulo; todos: Modulo[]; quem: string; motivo: string; pedido: boolean; onquer: () => void; de: Origem; onfecha: () => void; onvira: (de: Origem) => void; onquem: (de: Origem) => void; onabre: (m: Modulo, de: Origem) => void }
  const { m, todos, quem, motivo, pedido, onquer, de, onfecha, onvira, onquem, onabre }: Props = $props();
  const on = $derived(escolhido(m) && !barrado(m));
  const dep = $derived(acha(todos, m.depende));
  const filhos = $derived(todos.filter((x) => x.depende === m.id));
  const fato = $derived([
    { k: 'Situação', v: m.fora === 'parado' ? `Parado pela Silvea por um tempo. ${motivo}` : m.fora === 'plano' ? 'O plano de vocês não leva' : fixo(m) ? 'Sempre ligado, o sistema precisa dele' : breve(m) ? 'Em breve' : !on ? 'Desligado' : funciona(todos, m) ? (m.estado === 'teste' ? 'Ligado, em teste' : 'Ligado') : `Parado até ligar ${faltam(todos, m)[0]!.nome}` },
    { k: 'Quem usa', v: on ? quem : 'Ninguém por enquanto' },
    m.fora === 'plano' ? { k: 'O que já existe', v: 'Se a clínica já usou, nada se perdeu. Volta como estava.' } : m.fora === 'parado' ? { k: 'E os dados', v: 'Estão guardados. Quando voltar, a escolha de vocês volta junto.' } : { k: 'Ao desligar', v: fixo(m) ? 'Não pode ser desligado' : 'Some das telas. Os dados ficam guardados e voltam ao religar.' },
  ]);
  const depois = (fecha: () => void, f: () => void): void => {
    fecha();
    setTimeout(f, 150);
  };
</script>

<Pop titulo={m.nome} sub={m.texto} {de} tipo="gaveta" largura={460} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if dep || filhos.length}
        <div class="rede" aria-label="Ligado com">
          {#each [...(dep ? [{ x: dep, s: escolhido(dep) ? 'este precisa dele' : 'precisa dele, desligado' }] : []), ...filhos.map((x) => ({ x, s: breve(x) ? 'em breve' : escolhido(x) ? 'depende deste' : 'desligado' }))] as n, i (n.x.id)}
            <button class={['sobe', { on: escolhido(n.x) }]} style:--i={i} onclick={(e) => { const d = origemDe(e); const x = n.x; depois(fecha, () => onabre(x, d)); }}><i></i><span class="cresce"><b>{n.x.nome}</b><small>{n.s}</small></span></button>
          {/each}
        </div>
      {/if}
      <dl>{#each fato as f (f.k)}<div><dt>{f.k}</dt><dd>{f.v}</dd></div>{/each}</dl>
      {#if m.fora === 'plano'}<button class="bt tinta todo" data-foco disabled={pedido} onclick={() => { fecha(); onquer(); }}>{pedido ? 'Pedido enviado à Silvea' : 'Quero usar'}</button>
      {:else if !fixo(m) && !breve(m) && !barrado(m)}
        <div class="linha">
          <button class={['bt cresce', { tinta: !on }]} data-foco onclick={(e) => { const d = origemDe(e); depois(fecha, () => onvira(d)); }}>{on ? 'Desligar' : 'Ligar agora'}</button>
          {#if on}<button class="bt cresce" onclick={(e) => { const d = origemDe(e); depois(fecha, () => onquem(d)); }}>Mudar quem usa</button>{/if}
        </div>
      {/if}
    </div>
  {/snippet}
</Pop>

<style>
  .rede {
    display: grid;
    gap: 6px;
  }
  .rede button {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 46px;
    padding: 6px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .rede button:hover {
    background: var(--linha);
  }
  .rede i {
    width: 8px;
    height: 30px;
    border-radius: var(--r-p);
    background: var(--linha-forte);
  }
  .rede .on i {
    background: var(--cor);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  dl {
    margin: 0;
  }
  dl div {
    display: grid;
    grid-template-columns: 104px 1fr;
    gap: 12px;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
  }
</style>
