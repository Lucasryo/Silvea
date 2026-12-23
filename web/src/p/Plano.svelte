<script lang="ts">
  import { medidaNo, quantoDe, pesoDe, escreveQuanto, emGramas } from '../areas/nutricao/regra';
  import { diaCheio } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import { por } from './respostas';
  import { tela } from './tela.svelte';
  import type { PlanoDoDia } from './tipos';

  /** O dia de comer, na hora em que cada coisa acontece. Sem caloria: quem lê isto quer saber o que pôr no prato. */
  const { clinica, nome, p }: { clinica: Clinica; nome: string; p: PlanoDoDia } = $props();
  $effect(() => tela.agua(0.12));
  const CHAVE = $derived(`compras-${p.nome}-${p.de ?? ''}`);
  let vista = $state<'dia' | 'compras'>('dia');
  const agora = new Date().toTimeString().slice(0, 5);
  /** Refeição que ficou em branco não vai para o dia da pessoa. */
  const refeicoes = $derived(p.refeicoes.filter((r) => r.itens.length || r.nota));
  const vez = $derived(refeicoes.find((r) => r.hora && r.hora >= agora)?.id ?? '');
  const receita = (id: string): PlanoDoDia['receitas'][number] | undefined => p.receitas.find((r) => r.id === id);
  const curto = (n: string): string => n.toLowerCase();
  let pegou = $state<string[]>([]);
  $effect(() => {
    try {
      pegou = JSON.parse(localStorage.getItem(CHAVE) ?? '[]') as string[];
    } catch {
      pegou = [];
    }
  });
  function marca(n: string): void {
    pegou = pegou.includes(n) ? pegou.filter((x) => x !== n) : [...pegou, n];
    try {
      localStorage.setItem(CHAVE, JSON.stringify(pegou));
    } catch {
      /* Navegador fechado para guardar: a marca vale enquanto a página está aberta. */
    }
  }
  const total = $derived(p.compras.grupos.reduce((t, g) => t + g.itens.length, 0));
</script>

<div class="corpo">
  <div class="sobe"><h1>{nome}, o seu dia de comer.</h1><p class="diz">{p.nome}, {por(p.por.nome)}{p.de ? `, desde ${diaCheio(p.de)}` : ''}{p.ate ? `, até ${diaCheio(p.ate)}` : ''}.</p></div>
  <div class="abas" role="tablist"><button role="tab" aria-selected={vista === 'dia'} onclick={() => (vista = 'dia')}>Refeições</button><button role="tab" aria-selected={vista === 'compras'} onclick={() => (vista = 'compras')}>Compras</button></div>
  {#if vista === 'dia'}
    <ol>
      {#each refeicoes as r, k (r.id)}
        <li class={['sobe', { vez: r.id === vez }]} style:--i={k + 1}>
          <h2><time>{r.hora ?? ''}</time>{r.nome}{#if r.id === vez}<small>a próxima</small>{/if}</h2>
          <div class="item">
            {#each r.itens as i (i.id)}{const c = $derived(receita(i.alimento_id))}
              <div class="comida"><p><b>{quantoDe(i)}</b> de {curto(i.nome)}{#if i.medida}<span class="apoio g">({emGramas(i.gramas)})</span>{/if}</p>
                {#if i.trocas.length}<p class="ou">ou {i.trocas.map((t) => `${quantoDe(t)} de ${curto(t.nome)}`).join(', ou ')}</p>{/if}
                {#each [c, ...i.trocas.map((t) => receita(t.alimento_id))].filter((x) => x !== undefined) as x (x.id)}<details><summary>Como fazer {curto(x.nome)}{x.minutos ? `, ${x.minutos} min` : ''}</summary>
                  <p class="apoio">Rende {escreveQuanto(x.rende.porcoes)} {medidaNo(x.rende.porcoes, 'porção')}.</p>
                  <ul>{#each x.ingredientes as g (g.nome)}<li>{quantoDe(g)} de {curto(g.nome)}</li>{/each}</ul>
                  <ol class="passos">{#each x.preparo.split('\n').filter((l) => l.trim()) as l, n (n)}<li>{l}</li>{/each}</ol></details>{/each}</div>
            {/each}
            {#if r.nota}<p class="nota">{r.nota}</p>{/if}
          </div>
        </li>
      {/each}
    </ol>
    {#if p.orientacoes}<section class="sobe"><h2>Para lembrar</h2><p class="ori">{p.orientacoes}</p></section>{/if}
    <p class="aviso">Se algo fizer mal ou não couber na sua rotina, fale com a {clinica.nome} antes de mudar por conta.</p>
  {:else}
    <p class="diz sobe">Para {p.compras_dias} dias, sem as trocas. {pegou.length ? `${pegou.length} de ${total} no carrinho.` : 'Toque no que já pegou.'}</p>
    {#each p.compras.grupos as g, k (g.nome)}<section class="sobe" style:--i={k}><h2>{g.nome}</h2>{#each g.itens as i (i.nome)}<label class={{ foi: pegou.includes(i.nome) }}><input type="checkbox" checked={pegou.includes(i.nome)} onchange={() => marca(i.nome)} /><span>{i.nome}</span><b>{pesoDe(i.gramas)}</b></label>{/each}</section>{/each}
  {/if}
  <button class="bt todo sem-papel" onclick={() => print()}>Imprimir ou guardar</button>
</div>

<style>
  .g {
    margin-left: 5px;
    white-space: nowrap;
  }
  .abas button {
    flex: 1;
    min-height: var(--alvo-g);
    font-size: 1em;
  }
  .abas [aria-selected='true'] {
    box-shadow: inset 0 -3px 0 var(--cor);
  }
  .corpo > ol,
  .corpo > ol > li {
    display: grid;
  }
  .corpo > ol > li {
    position: relative;
    padding: 0 0 20px 26px;
  }
  .corpo > ol > li::before {
    content: '';
    position: absolute;
    left: 0;
    top: 0.42em;
    width: 12px;
    height: 12px;
    border: 2px solid var(--cor);
    border-radius: 50%;
  }
  .vez::before {
    background: var(--cor);
  }
  .corpo > ol > li:not(:last-child)::after {
    content: '';
    position: absolute;
    left: 5px;
    top: calc(0.42em + 16px);
    bottom: calc(4px - 0.42em);
    width: 2px;
    background: var(--linha-forte);
  }
  time {
    margin-right: 10px;
    color: var(--tinta-2);
    font-weight: 500;
  }
  h2 small {
    margin-left: 8px;
    color: var(--tinta-2);
    font-size: 0.8em;
    font-weight: 500;
  }
  .item {
    margin-top: 8px;
    padding: 4px 16px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  .vez .item {
    border-color: var(--cor);
  }
  .comida {
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  .comida:first-child {
    border-top: 0;
  }
  .ou {
    margin-top: 3px;
    color: var(--tinta-2);
  }
  .nota {
    padding: 10px 0;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
  }
  summary {
    min-height: var(--alvo-g);
    align-content: center;
    color: var(--link);
    font-weight: 600;
    cursor: pointer;
  }
  details ul {
    margin: 6px 0;
  }
  .passos {
    display: grid;
    gap: 8px;
    padding: 6px 0 8px 20px;
    list-style: decimal;
  }
  .ori {
    line-height: 1.6;
    white-space: pre-line;
  }
  label {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    padding: 8px 0;
    border-bottom: 1px solid var(--linha);
  }
  label span {
    flex: 1;
  }
  label input {
    flex: none;
    width: 22px;
    height: 22px;
    accent-color: var(--cor);
  }
  .foi {
    color: var(--tinta-3);
  }
  .foi span {
    text-decoration: line-through;
  }
</style>
