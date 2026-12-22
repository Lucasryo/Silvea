<script lang="ts">
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import type { Receituario } from './estado.svelte';
  import { faltaDe } from './leitura';

  /**
   * Assinar. Alergia trava: a primeira saída é trocar o remédio, a segunda é escrever por que manter.
   * Os outros avisos pedem só a ciência. O PIN só abre quando tudo foi respondido.
   */
  interface Props { r: Receituario; de: Origem; onfecha: () => void; ontroca: (k: string) => void; onabre: (k: string) => void; onpronto: () => void }
  const { r, de, onfecha, ontroca, onabre, onpronto }: Props = $props();
  let mantem = $state<Record<string, string>>({});
  let viu = $state<string[]>([]);
  const MINIMO = 10;
  const falta = $derived(r.faltando);
  const fora = $derived(r.linhas.filter((x) => !x.medicamento_id).map((x) => x.nome));
  const escrito = (id: string): number => mantem[id]?.trim().length ?? 0;
  const nome = (k: string): string => r.linhas.find((x) => x.chave === k)?.nome ?? '';
  const pronto = $derived(!falta.length && r.linhas.length > 0 && r.avisos.every((a) => (a.trava ? escrito(a.id) >= MINIMO : viu.includes(a.id))));
  const vai = (fecha: () => void, f: (k: string) => void, k: string): void => {
    fecha();
    setTimeout(() => f(k), 150);
  };
</script>

<Pop titulo="Assinar a receita" sub="{plural(r.linhas.length, 'remédio', 'remédios')} para {r.dados.paciente.nome}" {de} tipo="centro" largura={480} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#each falta as x, i (x.chave)}
        <button class="cx atencao linha sobe" style:--i={i} onclick={() => vai(fecha, onabre, x.chave)}><Icone nome="alerta" /><span class="cresce">{x.nome}: falta {faltaDe(x)}</span><b>Completar</b></button>
      {/each}
      {#each r.avisos as a, i (a.id)}
        <section class={['cx sobe', a.trava ? 'critico' : 'atencao']} style:--i={i}>
          <p class="linha"><Icone nome="alerta" /><span class="cresce"><b>{nome(a.chave)}</b><br />{a.texto}</span></p>
          {#if a.trava}
            <button class="bt tinta todo" data-foco={i === 0 || undefined} onclick={() => vai(fecha, ontroca, a.chave)}><Icone nome="troca" t={18} />Trocar o remédio</button>
            {#if mantem[a.id] === undefined}
              <button class="bt solto todo" onclick={() => (mantem[a.id] = '')}>Manter e justificar</button>
            {:else}
              <label class="campo surge"><span>Por que manter?</span><textarea class="entrada" rows="2" maxlength="500" bind:value={mantem[a.id]} {@attach (n) => n.focus()}></textarea></label>
              <p class="conta" aria-live="polite">{escrito(a.id) < MINIMO ? `Escreva ao menos ${MINIMO} letras. Fica registrado na receita.` : 'Fica registrado na receita com o seu nome.'}</p>
            {/if}
          {:else}
            <label class="ciente"><input type="checkbox" checked={viu.includes(a.id)} onchange={(e) => (viu = e.currentTarget.checked ? [...viu, a.id] : viu.filter((x) => x !== a.id))} />Vi e quero manter</label>
          {/if}
        </section>
      {:else}{#if !falta.length && !fora.length}<p class="ok linha"><Icone nome="certo" />Nenhum aviso para esta receita</p>{/if}{/each}
      {#if fora.length}<p class="cx atencao linha"><Icone nome="alerta" /><span class="cresce"><b>{fora.join(', ')}</b> {fora.length > 1 ? 'não estão' : 'não está'} no catálogo. Os avisos podem não reconhecer: confira a alergia você.</span></p>{/if}
      <Pin acao="Assinar" {pronto} foco={pronto} onassina={async (pin) => {
        await r.assina(pin, r.avisos.map((a) => ({ id: a.id, ...(a.trava && { justificativa: mantem[a.id]!.trim() }) })));
        fecha();
        onpronto();
      }} />
      <p class="miudo">O PIN registra a receita aqui no sistema. A folha impressa leva a sua assinatura à mão.</p>
    </div>
  {/snippet}
</Pop>

<style>
  .cx {
    display: grid;
    gap: 10px;
    width: 100%;
    padding: 14px;
    border-radius: 16px;
    font-size: 14.5px;
  }
  .cx.linha {
    display: flex;
    min-height: 52px;
  }
  .cx p {
    align-items: flex-start;
  }
  b {
    font-weight: 600;
  }
  .atencao {
    background: var(--atencao-suave);
    color: #8a4800;
  }
  .critico {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .critico .solto {
    color: var(--critico);
  }
  .critico .solto:hover {
    background: rgb(180 35 42 / 0.08);
  }
  textarea {
    background: #fff;
    color: var(--tinta);
    resize: vertical;
  }
  .conta {
    font-size: 13px;
  }
  .ciente {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    font-weight: 600;
    cursor: pointer;
  }
  .ciente input {
    width: 22px;
    height: 22px;
    accent-color: var(--tinta);
  }
  .ok {
    padding: 12px 14px;
    border-radius: 14px;
    background: var(--feito-suave);
    color: var(--feito);
    font-weight: 600;
  }
</style>
