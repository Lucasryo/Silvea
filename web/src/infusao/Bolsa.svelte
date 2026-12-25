<script lang="ts">
  /** A bolsa de soro. O nível é conta, e o rótulo diz em palavras. */
  interface Props { nivel: number; cor: string; w?: number; corre?: boolean; rotulo?: string }
  const { nivel, cor, w = 60, corre = false, rotulo = '' }: Props = $props();
  const id = $props.id();
</script>

<svg class={{ corre }} viewBox="0 0 60 100" width={w} height={Math.round((w * 100) / 60)} role={rotulo ? 'img' : undefined} aria-label={rotulo || undefined} aria-hidden={rotulo ? undefined : 'true'}>
  <clipPath id="{id}b"><rect x="8" y="12" width="44" height="64" rx="10.5" /></clipPath>
  <path d="M24 7a6 6 0 0 1 12 0" fill="none" stroke="var(--fio-3, #B9B6AE)" stroke-width="2" />
  <rect x="5" y="9" width="50" height="70" rx="13" fill="var(--papel)" stroke="var(--fio-2, #D9D7D1)" stroke-width="2" />
  <g clip-path="url(#{id}b)"><g class="liquido" style:transform="translateY({76 - (64 * Math.max(0, Math.min(100, nivel))) / 100}px)"><path class="onda" d="M-40 0q10-3 20 0t20 0 20 0 20 0 20 0V70H-40Z" fill={cor} /></g></g>
  <path d="M14 26h7M14 38h11M14 50h7M14 62h11" stroke="var(--tinta)" stroke-opacity=".28" stroke-width="1.6" stroke-linecap="round" />
  <path d="M27 79h6v7a3 3 0 0 1-6 0z" fill="var(--fio-2, #D9D7D1)" />
  {#if corre}<circle class="gota" cx="30" cy="91" r="2" fill={cor} />{/if}
  <path d="M30 {corre ? 95 : 89}V100" stroke={nivel > 0 ? cor : 'var(--fio-2, #D9D7D1)'} stroke-width="2.4" stroke-linecap="round" />
</svg>

<style>
  .liquido {
    transition: transform 900ms var(--curva);
  }
  .corre .onda {
    animation: onda 3.2s linear infinite;
  }
  .gota {
    animation: pinga 1.6s cubic-bezier(0.5, 0, 0.8, 0.4) infinite;
  }
  @keyframes onda {
    to {
      transform: translateX(40px);
    }
  }
  @keyframes pinga {
    from {
      transform: translateY(-5px) scale(0.3);
    }
    70%,
    to {
      transform: translateY(4px);
    }
  }
</style>
