<script lang="ts">
  /** Desenho nosso, feito à mão em curvas: metade do rosto, e a outra é o espelho dela. */
</script>

<svg viewBox="0 0 300 380" aria-hidden="true">
  <defs>
    <g id="m-meio">
      <path class="pele" d="M150 18C98 18 62 52 57 104c-2 22 0 44 3 66 4 34 10 66 26 96 13 27 31 60 64 60Z" />
      <path class="forte" d="M150 18C98 18 62 52 57 104c-2 22 0 44 3 66 4 34 10 66 26 96 13 27 31 60 64 60" />
      <path class="forte" d="M58 152c-10-9-19-3-19 12 1 22 11 46 24 47" />
      <path class="fina" d="M50 168c5 7 8 18 9 30" />
      <path class="forte" d="M94 280c1 28-1 46-10 58-12 14-40 20-66 30" />
      <path class="media" d="M150 58c-34-3-62 12-76 42-5 11-8 22-9 32" />
      <path class="sobrancelha" d="M82 141c12-11 32-14 52-6" />
      <path class="media" d="M85 168c8-11 32-15 46 3-13 8-33 9-46-3Z" />
      <circle class="iris" cx="109" cy="165" r="8" />
      <path class="fina" d="M83 158c12-10 34-10 47 2M90 183c11 5 26 5 36-1" />
      <path class="fina" d="M138 150c-3 22-4 42-10 58" />
      <path class="media" d="M128 211c-6 5-7 14 0 17 6 2 10-1 15 2 3 2 5 3 7 3" />
      <path class="fina" d="M121 222c-9 10-15 21-17 34" />
      <path class="media" d="M150 260c-5-5-10-5-16-1-7 4-13 8-19 11 11 1 23 2 35 2" />
      <path class="media" d="M115 270c9 13 21 18 35 18" />
      <path class="fina" d="M132 301c6-3 12-4 18-4M150 240v12" />
      <path class="fina" d="M71 214c6 20 15 34 26 44" />
    </g>
  </defs>
  <use href="#m-meio" /><use href="#m-meio" transform="translate(300) scale(-1 1)" />
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: 100%;
  }
  path,
  circle {
    fill: none;
    stroke: var(--fio-2, #a9a9a4);
    stroke-linecap: round;
    stroke-linejoin: round;
    stroke-width: 1.4;
  }
  .pele {
    fill: var(--desenho, #fbfbfa);
    stroke: none;
  }
  .forte {
    stroke: var(--tinta-3);
    stroke-width: 2;
  }
  .fina {
    stroke: var(--fio, #d6d6d2);
    stroke-width: 1.2;
  }
  .sobrancelha {
    stroke: var(--fio-3, #8d8e8c);
    stroke-width: 4.5;
  }
  .iris {
    fill: var(--linha-forte);
    stroke: var(--fio-3, #8d8e8c);
  }
</style>
