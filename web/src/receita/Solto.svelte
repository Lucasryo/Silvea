<script lang="ts">
  import Icone from '../pecas/Icone.svelte';

  /** A frase da consulta mudou depois que o remédio foi para a receita. Quem diz qual vale é a pessoa. */
  interface Props {
    nome: string;
    /** O que a receita leva hoje. */
    era: string;
    /** O que a consulta diz agora. `null`: ela não manda mais tomar. */
    agora: { nome: string; como: string } | null;
    /** Já saiu no papel: para valer a do texto, só cancelando. */
    assinada?: boolean;
    onagora: () => void;
    onfica: () => void;
  }
  const { nome, era, agora, assinada = false, onagora, onfica }: Props = $props();
</script>

<section class="solto sobe" role="alert">
  <p class="linha"><Icone nome="alerta" /><b class="cresce">O texto mudou depois que {nome} {assinada ? 'saiu na receita assinada' : 'foi para a receita'}. Qual vale?</b></p>
  <div class="duas">
    <button type="button" onclick={onfica}><small>Na receita</small><b>{nome}</b><span>{era || 'sem como tomar'}</span><em>Fica a da receita</em></button>
    <button type="button" onclick={onagora}><small>No texto, agora</small>{#if agora}<b>{agora.nome}</b><span>{agora.como || 'sem como tomar'}</span><em>{assinada ? 'Abrir e cancelar a receita' : 'Usar a do texto'}</em>{:else}<b>Não manda mais tomar</b><span>A frase mudou ou saiu.</span><em>{assinada ? 'Abrir e cancelar a receita' : 'Tirar da receita'}</em>{/if}</button>
  </div>
</section>

<style>
  .solto {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13.5px;
  }
  p {
    align-items: flex-start;
    color: var(--atencao);
  }
  .duas {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    gap: 8px;
  }
  button {
    display: grid;
    align-content: start;
    gap: 3px;
    padding: 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    color: var(--tinta);
    text-align: left;
    overflow-wrap: anywhere;
  }
  button:hover {
    border-color: var(--cor);
  }
  b,
  em {
    font-weight: 600;
  }
  em {
    margin-top: 6px;
    font-style: normal;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  small {
    color: var(--tinta-2);
  }
</style>
