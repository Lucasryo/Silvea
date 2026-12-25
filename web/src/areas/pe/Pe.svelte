<script lang="ts">
  import { virado, type Lado, type Vista } from './regra';
  /** Desenho nosso, com o dedão à esquerda. `virado` diz quando ele troca de lado. */
  const { lado, vista }: { lado: Lado; vista: Vista } = $props();
</script>

<g transform={virado(lado, vista) ? 'translate(200) scale(-1 1)' : undefined} aria-hidden="true">
  {#if vista === 'planta'}
    <path class="pele" d="M33 112C36 90 60 84 86 82c32-3 62 10 80 36 15 22 12 56 4 92-8 34-12 64-13 98-1 40 4 78-12 112-13 26-40 34-62 28-27-8-37-34-34-64 3-32 19-58 17-92-2-32-19-60-28-96-6-28-10-56-5-84Z" />
    <ellipse class="pele" cx="56" cy="47" rx="24" ry="34" transform="rotate(-5 56 47)" /><ellipse class="pele" cx="95" cy="42" rx="13.5" ry="24" /><ellipse class="pele" cx="121" cy="54" rx="12" ry="21" transform="rotate(7 121 54)" /><ellipse class="pele" cx="144" cy="72" rx="11" ry="18" transform="rotate(13 144 72)" /><ellipse class="pele" cx="165" cy="95" rx="10.5" ry="16" transform="rotate(22 165 95)" />
    <path class="fina" d="M44 176c26 22 78 24 120 0M78 214c-6 40 6 74-2 118M60 384c22 14 62 14 86 2M40 62c10 8 24 8 32 0M85 58c6 5 14 5 20 0M111 68c6 5 13 6 19 2M133 84c5 5 12 6 18 4" />
  {:else}
    <path class="pele" d="M52 436c4-40 6-70 4-108-2-40-16-74-22-116-4-26-6-46-2-68 1-10 0-18-1-34-2-34-2-62 8-76 8-11 26-11 34 0 7 11 8 28 9 46 1-16 1-30 6-38 5-7 15-7 20 1 4 8 4 20 4 33 2-12 4-20 10-25 6-4 13-1 16 7 3 9 1 21-1 32 4-9 8-15 14-17 7-2 12 4 12 12 0 10-4 20-8 29 5-7 10-11 16-10 7 1 9 9 7 17-3 14-12 28-14 44-2 20 2 34-2 62-5 34-14 62-16 98-1 38 4 72 10 111" />
    <path class="fina" d="M78 88c1 12-1 20-4 30M108 78c0 14-1 24-4 34M133 84c-1 12-4 22-8 32M156 104c-3 10-6 17-11 26M70 130c6 40 16 80 20 130M104 124c4 44 2 90 2 134M127 130c-2 40-8 86-10 128M147 146c-6 34-16 76-20 112M62 392c10-16 30-16 40-4M112 388c10-12 26-10 34 4" />
    <path class="unha" d="M43 38c1-9 21-9 23 0l-1 17c-3 7-18 7-21 0ZM88 36c1-6 13-6 14 0l-1 11c-2 5-10 5-12 0ZM115 49c2-5 12-4 13 1l-2 10c-3 4-9 3-11-1ZM139 71c3-4 11-2 11 2l-3 9c-3 3-8 2-9-2ZM160 98c3-4 10-1 9 3l-4 7c-3 3-7 1-7-3Z" />
  {/if}
</g>

<style>
  .pele {
    fill: var(--desenho, #fbfbfa);
    stroke: var(--tinta-3);
    stroke-width: 1.8;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .fina {
    fill: none;
    stroke: var(--fio, #d5d5d1);
    stroke-width: 1.4;
    stroke-linecap: round;
  }
  .unha {
    fill: var(--papel);
    stroke: var(--fio-2, #a9aaa8);
    stroke-width: 1.2;
    stroke-linejoin: round;
  }
</style>
