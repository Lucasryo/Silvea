<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { saudacao } from '../nucleo/tempo';
  import { CORES, FOTOS } from '../pecas/capas/capas';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { FUNDOS, lugarDe, type Fundo } from './fundo';
  import { jeito } from './jeito.svelte';

  /** O Assistente do jeito da pessoa. Tudo muda na hora, atrás desta gaveta. */
  const { de, nome, onfecha }: { de: Origem; /** Como ela é chamada se não disser nada. */ nome: string; onfecha: () => void } = $props();
  let chama = $state(jeito.v.chama);
  const poeNome = (): void => void (chama.trim() !== jeito.v.chama && jeito.muda({ chama: chama.trim() }));
  const pinta = (f: Fundo): string => {
    const l = lugarDe(f, sessao.minuto);
    return l ? `background: ${CORES[l]} url(${FOTOS[l]}) center / cover` : '';
  };
  function anda(e: KeyboardEvent): void {
    const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!d) return;
    e.preventDefault();
    const i = (FUNDOS.findIndex((x) => x.v === jeito.v.fundo) + d + FUNDOS.length) % FUNDOS.length;
    void jeito.muda({ fundo: FUNDOS[i]!.v });
    (e.currentTarget as HTMLElement).querySelectorAll('button')[i]?.focus();
  }
</script>

<Pop titulo="Do seu jeito" sub="Só você vê, no computador e no celular." tipo="gaveta" largura={380} capa="regra" {de} onfecha={() => { poeNome(); onfecha(); }}>
  <h3 id="fundo-t">Fundo</h3>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="fundos" role="radiogroup" aria-labelledby="fundo-t" onkeydown={anda}>
    {#each FUNDOS as f (f.v)}
      <button type="button" role="radio" aria-checked={jeito.v.fundo === f.v} tabindex={jeito.v.fundo === f.v ? 0 : -1} onclick={() => jeito.muda({ fundo: f.v })}><i style={pinta(f.v)}></i><span>{f.t}</span></button>
    {/each}
  </div>
  <label class="campo"><span>Como eu te chamo</span><input class="entrada" maxlength="30" placeholder={nome} autocomplete="off" bind:value={chama} onchange={poeNome} /></label>
  <p class="miudo">{saudacao(sessao.minuto)}, {chama.trim() || nome}. O que eu faço?</p>
  <label class="antes"><input type="checkbox" checked={jeito.v.antes} onchange={(e) => jeito.muda({ antes: e.currentTarget.checked })} /><span><b>Conferir tudo antes</b><span class="miudo">{jeito.v.antes ? 'Nada acontece sem o seu toque.' : 'Hoje, marcar, mudar de horário e lembrete são feitos na hora quando está tudo claro. Tudo tem volta.'}</span></span></label>
  <h3>No teclado</h3>
  <dl>
    <div><dt><kbd>/</kbd></dt><dd>Abre os seus atalhos</dd></div>
    <div><dt><kbd>↑</kbd></dt><dd>Traz a última frase, para mudar</dd></div>
    <div><dt><kbd>Alt N</kbd></dt><dd>Conversa nova</dd></div>
    <div><dt><kbd>Alt V</kbd></dt><dd>Falar em vez de escrever</dd></div>
    <div><dt><kbd>Alt S</kbd></dt><dd>Chama o Assistente de outra tela</dd></div>
  </dl>
</Pop>

<style>
  h3 {
    margin: 0 0 8px;
    font-size: 13px;
    font-weight: 550;
  }
  .fundos {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin-bottom: 20px;
  }
  .fundos button {
    border-radius: 14px;
    font-size: 12.5px;
    text-align: left;
  }
  .fundos i {
    display: block;
    height: 74px;
    border: 1px solid var(--linha);
    border-radius: 14px;
    background: var(--nevoa);
    transition: scale 240ms var(--curva), box-shadow 200ms;
  }
  .fundos button:hover i {
    scale: 1.02;
  }
  .fundos [aria-checked='true'] i {
    box-shadow: 0 0 0 2px var(--papel), 0 0 0 4.5px var(--cor);
  }
  .fundos [aria-checked='true'] span {
    font-weight: 600;
  }
  .fundos span {
    display: block;
    padding: 7px 4px 2px;
  }
  .miudo {
    margin-top: 6px;
  }
  .antes {
    display: flex;
    gap: 10px;
    margin: 18px 0;
    padding: 16px 0;
    border-block: 1px solid var(--linha);
    cursor: pointer;
  }
  .antes input {
    flex: none;
    width: 16px;
    height: 16px;
    margin-top: 2px;
    accent-color: var(--cor);
  }
  .antes b,
  .antes .miudo {
    display: block;
    margin: 0;
  }
  dl div {
    display: flex;
    align-items: center;
    min-height: 30px;
    font-size: 13px;
  }
  dt {
    flex: none;
    width: 62px;
  }
  dd {
    color: var(--tinta-2);
  }
</style>
