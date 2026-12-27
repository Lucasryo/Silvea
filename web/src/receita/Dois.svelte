<script lang="ts">
  import { ficaCom } from './dois';

  /** A frase disse dias e uso contínuo. Só quem receita sabe qual vale. */
  interface Props { como: string; dias: string; onfica: (frase: string) => void }
  const { como, dias, onfica }: Props = $props();
  const id = $props.id();
</script>

<div class="dois sobe" role="group" aria-labelledby={id}>
  <p {id} role="status">A frase diz {dias} e também uso contínuo. Qual vale?</p>
  <button class="bt" onclick={() => onfica(ficaCom('dias', como))}>Só {dias}</button>
  <button class="bt" onclick={() => onfica(ficaCom('sempre', como))}>Uso contínuo</button>
</div>

<style>
  .dois {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 10px 10px 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
    font-weight: 600;
  }
  p {
    flex: 1 1 220px;
  }
  .bt {
    min-height: var(--alvo);
  }
</style>
