<script lang="ts">
  import { onMount } from 'svelte';
  import Escrita from '../atendimento/Escrita.svelte';
  import { entende, type Achado } from '../atendimento/evolucao';
  import { FRASES } from '../atendimento/modelos';
  import { alta, diaLongo, hora, somaDias } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import Logo from '../pecas/Logo.svelte';
  import { doTexto } from '../receita/leitura';
  import { dia } from './dia.svelte';
  import { COM_AMOXICILINA, COM_LOSARTANA, daFamilia, TEXTO } from './regra';

  /** A folha de verdade do atendimento, com a mesma leitura por regras. A primeira vez ela se escreve; tocou no texto, é sua. */
  let casa: HTMLElement;
  let papel = $state<HTMLElement>();
  let escrevendo = $state(false);
  let ignorados = $state<string[]>([]);
  let para = false;

  const lidos = $derived(entende(dia.texto, dia.marcas.map((m) => `${m.regiao} ${m.lado ?? ''}`), ['Penicilina']));
  const achados = $derived(
    lidos
      .filter((a) => ['receita', 'retorno', 'corpo'].includes(a.tipo) && !a.semLado && !ignorados.includes(a.chave))
      .map((a) => ({
        ...a,
        feito: a.tipo === 'retorno' ? dia.retorno : a.tipo === 'receita' ? Boolean(dia.receita?.assinada && dia.receita.nome === a.texto) : false,
        sub: a.tipo === 'retorno' ? alta(diaLongo(somaDias('2026-12-21', a.dias!))) : a.texto,
      })),
  );
  const conflito = $derived(Boolean(dia.receita && daFamilia(dia.receita.nome)));
  const como = $derived(dia.texto.split('\n').map(doTexto).find((x) => x)?.como ?? '');

  function escreve(tudo: string): void {
    para = false;
    if (dia.calmo()) return void (dia.texto = tudo);
    escrevendo = true;
    let n = 0;
    let antes = performance.now();
    const passo = (t: number): void => {
      if (para) return void (escrevendo = false);
      n = Math.min(tudo.length, n + ((t - antes) / 1000) * 62);
      antes = t;
      dia.texto = tudo.slice(0, Math.floor(n));
      if (n < tudo.length) requestAnimationFrame(passo);
      else escrevendo = false;
    };
    requestAnimationFrame(passo);
  }
  onMount(() => {
    const o = new IntersectionObserver((v) => {
      if (!v.some((e) => e.isIntersecting)) return;
      o.disconnect();
      if (!dia.texto) escreve(TEXTO);
    }, { rootMargin: '-35% 0px -35% 0px' });
    o.observe(casa);
    return () => {
      para = true;
      o.disconnect();
    };
  });

  function toca(a: Achado): void {
    para = true;
    if (a.tipo === 'corpo') {
      const m = { id: crypto.randomUUID(), regiao: a.regiao!, lado: a.lado ?? null, tipo: 'Pontada', forca: 6, desde: null, nota: null };
      dia.faz('corpo', `${a.texto}, marcado no corpo`, () => (dia.marcas = [m, ...dia.marcas]), () => (dia.marcas = dia.marcas.filter((x) => x.id !== m.id)));
      document.getElementById('corpo')!.scrollIntoView({ behavior: dia.calmo() ? 'instant' : 'smooth' });
    } else if (a.tipo === 'retorno') {
      if (!dia.retorno) dia.faz('retorno', `Retorno da Nair em ${a.dias} dias`, () => (dia.retorno = true), () => (dia.retorno = false));
    } else {
      if (!dia.receita?.assinada) dia.receita = { nome: a.texto, como, assinada: false };
      setTimeout(() => papel?.scrollIntoView({ block: 'nearest', behavior: dia.calmo() ? 'instant' : 'smooth' }), 60);
    }
  }
  function assina(): void {
    const r = dia.receita!;
    dia.faz('receita', `Receita de ${r.nome.split(' ')[0]!.toLowerCase()} assinada`, () => (dia.receita = { ...r, assinada: true }), () => (dia.receita = { ...r, assinada: false }));
  }
  function troca(): void {
    para = true;
    const novo = dia.texto.includes(COM_LOSARTANA) ? COM_AMOXICILINA : COM_LOSARTANA;
    dia.texto = dia.texto.replace(novo === COM_AMOXICILINA ? COM_LOSARTANA : COM_AMOXICILINA, novo);
    const x = doTexto(novo)!;
    dia.receita = { ...x, nome: alta(x.nome), assinada: false };
  }
  const podeTrocar = $derived(!escrevendo && (dia.texto.includes(COM_LOSARTANA) || dia.texto.includes(COM_AMOXICILINA)));
</script>

<article bind:this={casa}>
  <header>
    <div><h3>Nair Coelho</h3><p class="apoio">58 anos. Consulta às {hora(dia.nair.de)}, com {dia.medico.nome}</p></div>
    <span class="etiqueta critico"><Icone nome="alerta" t={14} />Alergia a penicilina</span>
  </header>
  <div class="folha">
    <Escrita texto={dia.texto} {achados} frases={FRASES} onescreve={(t) => { para = true; dia.texto = t; }} onachado={toca} onignora={(a) => (ignorados = [...ignorados, a.chave])} />
  </div>
  <footer>
    <button class="bt" disabled={!podeTrocar} onclick={troca}>{dia.texto.includes(COM_AMOXICILINA) ? 'Voltar para a losartana' : 'E se fosse amoxicilina?'}</button>
    <button class="bt solto" onclick={() => { para = true; ignorados = []; dia.receita = null; escreve(TEXTO); }}>Escrever de novo</button>
    <p class="miudo">O texto é seu: apague e escreva “prescrevo”, “retorno em 15 dias” ou “dor no ombro esquerdo”.</p>
  </footer>
</article>
{#if dia.receita}
  {const r = $derived(dia.receita)}
  <section class="papel" bind:this={papel} aria-label="Receita">
    <div class="topo"><Logo t={17} /><span>Lumiar</span></div>
    <h3>Receita</h3>
    <p class="apoio">Para Nair Coelho</p>
    <ol><li><b>{r.nome}</b><span>{r.como || 'Falta dizer como tomar'}</span></li></ol>
    {#if conflito}<p class="trava sobe"><Icone nome="alerta" t={18} /><span><b>Alergia registrada.</b> Nair tem alergia a penicilina, e este remédio é da mesma família.</span><button class="bt" onclick={troca}>Trocar</button></p>{/if}
    <div class="assina">
      {#if r.assinada}
        <svg viewBox="0 0 190 52" width="190" height="52" aria-hidden="true"><path pathLength="1" d="M6 38C16 8 26 6 24 26S14 48 24 40 40 16 48 22 38 42 48 38 62 20 68 24 60 42 72 36 86 14 94 12 84 44 96 38 112 24 120 28 114 42 128 36 150 22 184 26" /></svg>
        <p>{dia.medico.nome}</p><span class="etiqueta feito"><Icone nome="certo" t={13} />Assinada</span>
      {:else}
        <button class="bt tinta" disabled={conflito || !r.como} onclick={assina}>Assinar a receita</button>
        <p class="miudo">No sistema, a assinatura pede o PIN de quem atende.</p>
      {/if}
    </div>
  </section>
{/if}

<style>
  article {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    box-shadow: var(--sombra);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 14px 20px;
    border-bottom: 1px solid var(--linha);
  }
  .folha {
    padding: 20px 28px 12px 20px;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 12px 20px 14px;
    border-top: 1px solid var(--linha);
  }
  footer p {
    flex: 1 1 260px;
    margin-left: 6px;
  }
  /* A receita sai de baixo da folha, como papel puxado. */
  .papel {
    display: grid;
    gap: 4px;
    width: min(100%, 520px);
    margin: -8px auto 0;
    padding: 30px 32px 24px;
    border: 1px solid var(--linha-forte);
    border-radius: 0 0 6px 6px;
    background: #fff;
    box-shadow: var(--sombra-alta);
    transform-origin: top;
    animation: puxa 520ms var(--curva) backwards;
  }
  @keyframes puxa {
    from {
      clip-path: inset(0 -40px 100%);
      transform: translateY(-40px);
    }
    to {
      clip-path: inset(0 -40px -60px);
    }
  }
  .topo {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 16px;
    padding-bottom: 10px;
    border-bottom: 1.5px solid var(--tinta);
    font-weight: 600;
  }
  ol {
    margin: 14px 0;
  }
  li b,
  li span {
    display: block;
  }
  li b {
    font-size: 17px;
    font-weight: 600;
  }
  li span {
    color: var(--tinta-2);
  }
  .trava {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 10px 10px 14px;
    border-radius: var(--r);
    background: var(--critico-suave);
    color: var(--critico);
    font-size: 14px;
  }
  .trava span {
    flex: 1;
  }
  .assina {
    display: grid;
    justify-items: center;
    gap: 6px;
    margin-top: 14px;
    text-align: center;
  }
  .assina svg {
    margin-bottom: -10px;
    border-bottom: 1px solid var(--linha-forte);
    fill: none;
    stroke: var(--tinta);
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-dasharray: 1;
    animation: traca 900ms var(--curva) backwards;
  }
  @keyframes traca {
    from {
      stroke-dashoffset: 1;
    }
  }
  .assina p {
    margin-top: 8px;
  }
  @media (max-width: 760px) {
    .folha {
      padding: 16px;
    }
    header,
    footer {
      padding-inline: 16px;
    }
    .papel {
      padding: 26px 20px 20px;
    }
    .trava {
      flex-wrap: wrap;
    }
  }
</style>
