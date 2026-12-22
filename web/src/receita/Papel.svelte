<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { anos, diaCheio, idade, partes } from '../nucleo/tempo';
  import type { Clinica, ItemReceita, Receita } from '../nucleo/tipos';
  import Selo from '../pecas/Selo.svelte';
  import { extenso, folhas, unidades } from './leitura';

  /** A folha com a marca da clínica. A assinatura é à mão: o PIN só registra aqui dentro. */
  interface Props { r: Receita; itens: ItemReceita[]; clinica: Clinica; papel?: boolean }
  const { r, itens, clinica, papel = false }: Props = $props();
  const dia = $derived(r.assinada_em ? partes(r.assinada_em, sessao.fuso).dia : sessao.hoje);
  const quanto = (i: ItemReceita, c: boolean): string => (i.quantidade ? `${i.quantidade}${c ? ` (${extenso(i.quantidade)})` : ''} ${unidades(i.unidade, i.quantidade)}` : 'falta a quantidade');
  const frase = (t: string): string => {
    const x = t.trim().replace(/\.$/, '');
    if (!x) return 'Falta dizer como tomar';
    return /^(tomar|usar|aplicar|pingar|passar|inalar|colocar|dar|ingerir)/i.test(x) ? x[0]!.toUpperCase() + x.slice(1) : `Usar ${x}`;
  };
</script>

{#each folhas(itens) as f, n (f.controlada)}
  <article class={['folha', { papel }]} aria-label={f.controlada ? 'Folha do controlado' : 'Folha da receita'}>
    <header><Selo {clinica} t={papel ? 44 : 32} /><b>{clinica.nome}</b><span><b>{f.controlada ? 'Receita, medicamento controlado' : 'Receita'}</b>{diaCheio(dia)}</span></header>
    <p class="quem"><b>{r.paciente.nome}</b>{#if r.paciente.nascimento}<span>{anos(idade(r.paciente.nascimento, dia))}</span>{/if}</p>
    <ol>
      {#each f.itens as i, k (k)}
        <li><p class="nome"><b>{k + 1}. {i.nome}</b><i></i><b>{quanto(i, f.controlada)}</b></p><p class={['como', { vazia: !i.instrucao }]}>{frase(i.instrucao)}.</p></li>
      {:else}<li class="nada">Os remédios aparecem aqui.</li>{/each}
    </ol>
    <footer>
      <div class="ass"><b>{r.profissional.nome}</b>{#if r.profissional.conselho}<span>{r.profissional.conselho}</span>{/if}</div>
      <p>{clinica.nome}{#if folhas(itens).length > 1}<span>Folha {n + 1} de {folhas(itens).length}</span>{/if}</p>
    </footer>
  </article>
{/each}

<style>
  .folha {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 476px;
    padding: 24px;
    border: 1px solid var(--linha-forte);
    border-radius: 4px;
    background: #fff;
    font-size: 12.5px;
    line-height: 1.4;
    animation: surge 220ms;
  }
  .folha + .folha {
    margin-top: 14px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-bottom: 14px;
    border-bottom: 2px solid var(--cor);
  }
  header > b {
    flex: 1;
    font-size: 17px;
    color: var(--link);
    letter-spacing: -0.02em;
  }
  header span {
    text-align: right;
    max-width: 130px;
  }
  header span b {
    display: block;
  }
  b {
    font-weight: 600;
  }
  .quem b {
    display: block;
    font-size: 15px;
  }
  ol {
    display: grid;
    gap: 13px;
  }
  .nome {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  .nome i {
    flex: 1;
    min-width: 12px;
    border-bottom: 1px dotted var(--tinta-3);
  }
  .nome b:last-child {
    text-align: right;
  }
  .como {
    padding: 3px 0 0 16px;
    overflow-wrap: anywhere;
  }
  .vazia,
  .nada {
    color: var(--tinta-3);
  }
  footer {
    margin-top: auto;
    padding-top: 48px;
  }
  .ass {
    width: 66%;
    padding-top: 6px;
    border-top: 1px solid var(--tinta);
  }
  .ass span {
    display: block;
  }
  footer p {
    display: flex;
    justify-content: space-between;
    margin-top: 14px;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
  }
  .papel {
    min-height: 246mm;
    padding: 0;
    border: 0;
    font-size: 12pt;
    animation: none;
  }
  .papel + .papel {
    margin-top: 0;
    break-before: page;
  }
  .papel header > b {
    font-size: 18pt;
  }
  .papel header span {
    max-width: 90mm;
  }
  .papel .quem b {
    font-size: 14pt;
  }
</style>
