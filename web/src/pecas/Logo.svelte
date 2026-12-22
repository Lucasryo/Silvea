<script lang="ts">
  import Gota from './Gota.svelte';
  /** A marca do sistema, sempre igual em toda clínica e em todo papel. */
  const { t = 22, nome = true }: { t?: number; nome?: boolean } = $props();
</script>

<span style:font-size="{t * 0.86}px"><Gota {t} />{#if nome}silvea{/if}</span>

<style>
  span {
    display: inline-flex;
    align-items: center;
    gap: 0.4em;
    color: var(--tinta);
    font-weight: 680;
    letter-spacing: -0.045em;
    line-height: 1;
  }
</style>
