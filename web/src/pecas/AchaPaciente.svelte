<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { idadeDe } from '../nucleo/tempo';
  import type { Lista, PacienteCurto } from '../nucleo/tipos';
  import { telefone } from '../pacientes/telefone';
  import { aoSair, daParaCriar, ehData, ehNumero, reabre } from './acha';
  import Rosto from './Rosto.svelte';
  import { andou } from './lugar';

  /** Busca de paciente com setas e Enter. */
  interface Props {
    rotulo?: string;
    dica?: string;
    escolhido?: { id: string; nome: string } | null;
    onescolhe: (p: PacienteCurto | null) => void;
    /** Se puder cadastrar, oferece o nome digitado. */
    onnovo?: ((nome: string) => void) | undefined;
    foco?: boolean;
    /** O que dizer aqui quando a janela tentou seguir sem ninguém escolhido. */
    falta?: string;
    /** Quem veio sugerido, sem ninguém ter escolhido: diz por quê. Tocar no campo já deixa o nome pronto para trocar. */
    sugerido?: string;
    /** Para marcar: quem morreu aparece, com a data, e não se escolhe. */
    vivo?: boolean;
  }
  const { rotulo = pal.Um, dica = pal.bicho ? 'Nome do animal ou telefone do tutor' : 'Nome, nascimento, telefone ou CPF', escolhido = null, onescolhe, onnovo, foco = false, falta = '', sugerido = '', vivo = false }: Props = $props();
  const id = $props.id();
  // svelte-ignore state_referenced_locally
  let texto = $state(escolhido?.nome ?? '');
  let itens = $state<PacienteCurto[]>([]);
  let vez = $state(0);
  let aberto = $state(false);
  let erro = $state('');
  let buscou = $state('');
  /** Nome digitado não é pessoa escolhida: ao sair do campo sem tocar na lista, a tela avisa e oferece o passo que falta. */
  // svelte-ignore state_referenced_locally
  let pego = $state(Boolean(escolhido));
  let saiu = $state(false);
  let t: ReturnType<typeof setTimeout> | undefined;
  let fecha: ReturnType<typeof setTimeout> | undefined;
  let corta: AbortController | undefined;
  let campo: HTMLInputElement;
  /** A peça pode chegar depois de a janela já ter escolhido onde pôr o foco. */
  onMount(() => void (foco && campo.focus({ preventScroll: true })));
  const nome = (p: PacienteCurto): string => p.nome_social ?? p.nome;
  const total = $derived(itens.length + (daParaCriar({ texto, buscou, cria: Boolean(onnovo) }) ? 1 : 0));
  const estado = $derived({ texto, buscou, achou: itens.length, pego, cria: Boolean(onnovo) });
  const saida = $derived(saiu && !aberto ? aoSair(estado, Boolean(pal.bicho)) : null);

  function volta(): void {
    clearTimeout(fecha);
    if (reabre(estado)) aberto = true;
  }
  function toca(): void {
    if (sugerido && pego) campo.select();
    volta();
  }
  /** Leva a pessoa até aqui, com a lista aberta se já havia um nome escrito. */
  export function aponta(): void {
    campo.focus({ preventScroll: true });
    volta();
    campo.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }

  function digita(): void {
    pego = saiu = false;
    if (escolhido) onescolhe(null);
    clearTimeout(t);
    corta?.abort();
    erro = '';
    const b = texto.trim();
    if (b.length < 2) {
      itens = [];
      aberto = false;
      buscou = '';
      return;
    }
    t = setTimeout(async () => {
      const c = (corta = new AbortController());
      try {
        const r = await le<Lista<PacienteCurto>>(`/pacientes?busca=${encodeURIComponent(b)}`, { sinal: c.signal });
        itens = r.itens.slice(0, 6);
        buscou = b;
        vez = 0;
        aberto = true;
      } catch (e) {
        if (!c.signal.aborted) erro = recado(e);
      }
    }, 220);
  }
  const parado = (p: PacienteCurto | undefined): boolean => vivo && Boolean(p?.falecido_em);
  function escolhe(i: number): void {
    const p = itens[i];
    if (parado(p)) return;
    aberto = false;
    pego = true;
    if (p) {
      texto = nome(p);
      onescolhe(p);
    } else if (i === itens.length) onnovo?.(buscou);
  }
  function tecla(e: KeyboardEvent): void {
    if (!aberto || !total) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      vez = (vez + (e.key === 'ArrowDown' ? 1 : -1) + total) % total;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      escolhe(vez);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      aberto = false;
    }
  }
</script>

<div class="acha">
  <label class="campo">
    <span>{rotulo}</span>
    <input
      bind:this={campo}
      class="entrada"
      type="text"
      autocomplete="off"
      spellcheck="false"
      placeholder={dica}
      bind:value={texto}
      oninput={digita}
      onkeydown={tecla}
      onfocus={volta}
      onclick={toca}
      onblur={() => { clearTimeout(fecha); fecha = setTimeout(() => { aberto = false; saiu = true; }, 150); }}
      role="combobox"
      aria-expanded={aberto}
      aria-controls="{id}l"
      aria-activedescendant={aberto && total ? `${id}${vez}` : undefined}
      aria-invalid={falta && !pego ? 'true' : undefined}
      aria-describedby="{id}r"
      data-foco={foco || undefined}
    />
  </label>
  <div id="{id}r">
    {#if erro}<p class="erro" role="alert">{erro}</p>
    {:else if saida}
      <div class="linha quebra saida"><p class="miudo cresce" role="status">{saida.fala}</p>{#if saida.botao}<button type="button" class="bt" onclick={() => (saida.faz === 'cria' ? escolhe(itens.length) : aponta())}>{saida.botao}</button>{/if}</div>
    {:else if falta && !pego}<p class="erro" role="alert">{falta}</p>
    {:else if sugerido && pego}<p class="miudo sugerido">{sugerido}</p>{/if}
  </div>
  <ul id="{id}l" role="listbox" aria-label="Pessoas encontradas" hidden={!aberto}>
    {#each itens as p, i (p.id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li class={{ vez: i === vez, parado: parado(p) }} aria-disabled={parado(p) || undefined} id="{id}{i}" role="option" aria-selected={i === vez} onclick={() => escolhe(i)} onpointermove={(e) => andou(e) && (vez = i)}>
        <Rosto nome={nome(p)} t={34} />
        <span class="cresce"><b class="corta">{nome(p)}</b><small class="corta">{[idadeDe(p, sessao.hoje), p.telefone && telefone(p.telefone)].filter(Boolean).join(', ')}</small></span>
      </li>
    {:else}
      <li class="nada" role="option" aria-selected="false" aria-disabled="true">{ehData(buscou) ? 'Ninguém nasceu nesse dia' : `Ninguém com esse ${ehNumero(buscou) ? 'número' : 'nome'}`}.</li>
    {/each}
    {#if total > itens.length}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li id="{id}{itens.length}" role="option" aria-selected={vez === itens.length} class={['novo', { vez: vez === itens.length }]} onclick={() => escolhe(itens.length)} onpointermove={(e) => andou(e) && (vez = itens.length)}>{ehNumero(buscou) ? 'Criar a ficha com este número' : `Criar a ficha de ${buscou}`}</li>
    {/if}
  </ul>
</div>

<style>
  .acha {
    position: relative;
  }
  ul {
    margin-top: 6px;
    padding: 6px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    box-shadow: 0 8px 24px -12px rgb(20 20 22 / 0.2);
    animation: sobe 200ms var(--curva);
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo-g);
    padding: 5px 8px;
    border-radius: var(--r-p);
    cursor: pointer;
  }
  li.parado {
    opacity: 0.6;
    cursor: default;
  }
  li.vez {
    background: var(--suave);
  }
  b,
  small {
    display: block;
    font-size: 13.5px;
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  .saida {
    gap: 6px 10px;
    margin-top: 6px;
  }
  .sugerido {
    margin-top: 6px;
  }
  .nada {
    color: var(--tinta-2);
    cursor: default;
  }
  .novo {
    color: var(--link);
    font-weight: 600;
  }
</style>
