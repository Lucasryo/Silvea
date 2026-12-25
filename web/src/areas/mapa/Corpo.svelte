<script lang="ts">
  /** Desenho nosso: metade de um corpo, espelhada. À esquerda de frente, à direita de costas. */
</script>

<svg viewBox="0 0 520 620" aria-hidden="true">
  <defs>
    <g id="m-c">
      <path class="pele" d="M130 20c-19 0-30 14-30 36 0 18 7 32 15 40l-1 18c-6 9-34 11-48 21-12 9-15 28-17 52-3 34-10 66-18 100-3 14-5 24-4 36 3 9 12 9 17 1 6-10 7-22 9-34 9-34 17-62 21-92 3 26 5 46 1 70-5 28-8 52-6 80 3 40 11 74 11 108 0 40-3 74-6 108-1 12-7 20-9 28 2 9 24 9 33 3 4-12 1-26 3-40 6-40 15-76 17-114 2-36 4-72 7-108h9Z" />
      <path class="forte" d="M130 20c-19 0-30 14-30 36 0 18 7 32 15 40l-1 18c-6 9-34 11-48 21-12 9-15 28-17 52-3 34-10 66-18 100-3 14-5 24-4 36 3 9 12 9 17 1 6-10 7-22 9-34 9-34 17-62 21-92 3 26 5 46 1 70-5 28-8 52-6 80 3 40 11 74 11 108 0 40-3 74-6 108-1 12-7 20-9 28 2 9 24 9 33 3 4-12 1-26 3-40 6-40 15-76 17-114 2-36 4-72 7-108 1-9 4-14 9-14" />
    </g>
    <g id="m-frente"><path class="fina" d="M128 122c-16 2-34 5-46 12M78 188c10 14 32 16 50 6M112 214c-6 26-4 60 4 86M88 298c14 14 28 30 38 52M89 446c8 6 18 6 25 0M130 126v70" /><circle class="fina" cx="98" cy="180" r="3" /></g>
    <g id="m-costas"><path class="fina" d="M130 112v176M84 148c6 24 18 40 38 44M88 262c12 8 28 12 42 26M84 344c14 12 34 12 45-4M90 442c8-4 17-4 24 0" /></g>
  </defs>
  <use href="#m-c" /><use href="#m-c" transform="translate(260) scale(-1 1)" /><use href="#m-frente" /><use href="#m-frente" transform="translate(260) scale(-1 1)" /><circle class="fina" cx="130" cy="272" r="2.5" />
  <g transform="translate(260)"><use href="#m-c" /><use href="#m-c" transform="translate(260) scale(-1 1)" /><use href="#m-costas" /><use href="#m-costas" transform="translate(260) scale(-1 1)" /></g>
  <text x="130" y="612">Frente</text><text x="390" y="612">Costas</text>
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
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .pele {
    fill: var(--desenho, #fbfbfa);
  }
  .forte {
    stroke: var(--tinta-3);
    stroke-width: 2;
  }
  .fina {
    stroke: var(--fio, #cfcfcb);
    stroke-width: 1.3;
  }
  text {
    fill: var(--tinta-3);
    font-size: 14px;
    text-anchor: middle;
  }
</style>
