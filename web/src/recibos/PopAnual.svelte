<script lang="ts">
  import { busca, le, recado } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { cpf } from '../pacientes/diz';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Valor from '../pecas/novas/Valor.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { anoDaDeclaracao, pagos, semSaida } from './regra';
  import type { DoAno } from './tipos';

  /** Tudo que a pessoa pagou no ano, numa folha, para o imposto de renda. Cada um que pagou declara o seu. */
  const { paciente, nome, de, onfecha }: { paciente: Id; nome: string; de: Origem; onfecha: () => void } = $props();
  const este = Number(sessao.hoje.slice(0, 4));
  let ano = $state(anoDaDeclaracao(sessao.hoje));
  let d = $state.raw<DoAno | null>(null);
  let vez = $state(0);
  let erro = $state('');
  let papel = $state.raw<Origem | null>(null);
  async function abre(a: number): Promise<void> {
    ano = a;
    erro = '';
    try {
      const x = await le<DoAno>(`/pacientes/${paciente}/pagamentos?ano=${a}`);
      if (a !== ano) return;
      d = x;
      vez = Math.max(0, x.pagadores.findIndex((p) => !semSaida(x, p)));
    } catch (e) {
      erro = recado(e);
    }
  }
  // svelte-ignore state_referenced_locally
  void abre(ano);
  const quem = $derived(d?.pagadores[vez]);
  const itens = $derived(d && quem ? pagos(d, quem) : []);
  const preso = $derived(Boolean(d && quem && semSaida(d, quem)));
</script>

<Pop titulo="Recibo para o imposto de renda" sub={nome} tipo="gaveta" largura={460} {de} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      <div class="ano" role="group" aria-label="Ano">
        <button class="bt so" aria-label="Ano anterior" onclick={() => abre(ano - 1)}><Icone nome="esq" t={17} /></button><output aria-live="polite">Pago em {ano}</output><button class="bt so" aria-label="Ano seguinte" disabled={ano >= este} onclick={() => abre(ano + 1)}><Icone nome="dir" t={17} /></button>
      </div>
      {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => abre(ano)}>Tentar de novo</button></p>
      {:else if !d || d.ano !== ano}<Osso n={4} />
      {:else if !d.pagadores.length}<p class="apoio">Nenhum pagamento de {nome} em {ano}. O que o convênio pagou não entra aqui.</p>
      {:else}
        {#if d.pagadores.length > 1}
          <fieldset><legend class="rotulo">De quem é a declaração?</legend>
            {#each d.pagadores as p, i (p.cpf ?? p.nome)}<label class={{ sim: i === vez }}><input type="radio" name="quem" value={i} bind:group={vez} /><span class="cresce"><b>{p.nome}</b><small>{p.cpf ? `CPF ${cpf(p.cpf)}` : 'Sem CPF'}</small></span>{reais(p.total)}</label>{/each}
          </fieldset>
        {:else if quem}<p class="so-um"><b>{quem.nome}</b><small>{quem.cpf ? `CPF ${cpf(quem.cpf)}` : 'Sem CPF: a Receita não aceita. Complete na ficha.'}</small></p>{/if}
        {#if preso}<p class="nao">Falta o CPF de {quem!.nome}. Mais de uma pessoa pagou neste ano, e é o CPF que separa. Ponha na ficha, ou refaça o recibo com ele.</p>{/if}
        {#if quem}<p class="total"><Valor v={quem.total} /><small>já sem o que foi devolvido</small></p>{/if}
        <ul>{#each itens as i (i.lancamento_id)}<li><span class="dia">{diaCurto(i.dia)}</span><span class="cresce"><b>{i.descricao}</b><small>{[i.profissional, i.recibo ? `recibo ${i.recibo}` : 'sem recibo avulso'].filter(Boolean).join(', ')}</small></span>{reais(i.valor)}</li>{/each}</ul>
      {/if}
    </div>
  {/snippet}
  {#snippet pe()}<button class="bt tinta todo" disabled={!quem || preso || d?.ano !== ano} onclick={(e) => (papel = origemDe(e))}><Icone nome="papel" t={18} />Ver a folha de {ano}</button>{/snippet}
</Pop>
{#if papel && quem}{const x = $derived(quem)}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo="Pagamentos de {ano}" sub="No nome de {x.nome}" folhas={[{ nome: 'Folha', caminho: `/pacientes/${paciente}/recibo-anual${busca({ ano, cpf: x.cpf })}` }]} de={papel!} onfecha={() => (papel = null)} />{/await}{/if}

<style>
  .ano {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .ano .bt:disabled {
    opacity: 0.4;
  }
  output {
    min-width: 116px;
    font-weight: 600;
    text-align: center;
  }
  fieldset {
    display: grid;
    gap: 6px;
  }
  legend {
    margin-bottom: 6px;
  }
  label,
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 48px;
    font-weight: 550;
  }
  label {
    padding: 6px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    cursor: pointer;
  }
  label.sim {
    border-color: var(--cor);
    background: var(--suave);
  }
  li {
    border-top: 1px solid var(--linha);
  }
  input {
    accent-color: var(--cor);
  }
  b {
    display: block;
    font-weight: 550;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .total small {
    margin-left: 8px;
  }
  .dia {
    width: 42px;
    color: var(--tinta-2);
    font-weight: 400;
  }
  .nao {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
</style>
