<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { fechados, livres, NOME, raias, regua, type Faixa } from '../agenda/grade';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaDaSemana, hora, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Compromisso, Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';

  /** O dia correndo: cada pessoa que atende é um leito, o que passou assenta e o agora corta todos na mesma linha. */
  const { so, onabre }: { so: Id | null; onabre: (c: Compromisso, de: Origem) => void } = $props();
  const comps = $derived(agenda.doDia(sessao.hoje));
  const min = (q: string): number => partes(q, sessao.fuso).min;
  const faixa = (c: Compromisso): Faixa => ({ de: min(c.inicio), ate: min(c.fim) || 1440 });
  const semana = $derived(diaDaSemana(sessao.hoje));
  const linhas = $derived(
    agenda.profissionais
      .filter((p) => !so || p.id === so)
      .map((p) => {
        const deles = comps.filter((c) => c.profissional_id === p.id);
        const abertas = p.expediente.filter((e) => e.dia === semana).map((e) => ({ de: e.de_min, ate: e.ate_min }));
        const v = livres(abertas, deles.filter((c) => c.situacao !== 'faltou').map(faixa)).map((f) => ({ de: Math.max(f.de, sessao.minuto), ate: f.ate }));
        return { p, comps: deles, abertas, raias: raias(deles.map((c) => ({ id: c.id, ...faixa(c) }))), livre: v.reduce((n, f) => n + Math.max(0, f.ate - f.de), 0) };
      })
      .filter((l) => l.comps.length || l.abertas.length),
  );
  const r = $derived(regua(linhas.flatMap((l) => [...l.abertas, ...l.comps.map(faixa)])));
  const pc = (m: number): number => ((m - r.de) / (r.ate - r.de)) * 100;
  const horas = $derived(Array.from({ length: (r.ate - r.de) / 60 + 1 }, (_, i) => r.de + i * 60));
  const dentro = $derived(sessao.minuto >= r.de && sessao.minuto <= r.ate);
  const conta = (n: number): string => (n < 30 ? 'dia cheio' : n < 60 ? `${n} min livres` : `${Math.floor(n / 60)} h${n % 60 >= 15 ? ` ${n % 60}` : ''} livres`);
  /** Quanto do atendimento já correu. */
  const correu = (c: Compromisso): number => (c.situacao !== 'atendimento' || !c.comecou_em ? 0 : Math.min(1, (sessao.agora - Date.parse(c.comecou_em)) / Math.max(1, Date.parse(c.fim) - Date.parse(c.inicio))));
  function centro(no: HTMLElement): void {
    no.scrollLeft = (pc(sessao.minuto) / 100) * no.scrollWidth - no.clientWidth / 2;
  }
</script>

{#if linhas.length}
  <section class="cartao sobe" style:--i={3} aria-labelledby="t-dia">
    <header class="linha larga"><h2 id="t-dia">{so ? 'Seu dia' : 'O dia correndo'}{#if so && linhas[0]?.abertas.length}<small>{conta(linhas[0].livre)}</small>{/if}</h2><button class="bt solto" onclick={() => rota.vai('/agenda')}>Abrir a agenda</button></header>
    <div class={['dia', { um: so }]}>
      <ul class="nomes">{#each linhas as l (l.p.id)}<li><b class="corta">{l.p.curto}</b><small>{l.abertas.length ? conta(l.livre) : 'fora do expediente'}</small></li>{/each}</ul>
      <div class="rola-dia" {@attach centro}>
        <div class="leitos">
          <div class="horas" aria-hidden="true">{#each horas as h (h)}<span class={{ perto: h < sessao.minuto + 8 && h > sessao.minuto - 45 && dentro }} style:left="{pc(h)}%">{hora(h).slice(0, 2)}</span>{/each}</div>
          {#each linhas as l, i (l.p.id)}
            <div class="leito" role="group" aria-label={l.p.nome}>
              {#each fechados(l.abertas, r) as f (f.de)}<i class="fora" style:left="{pc(f.de)}%" style:width="{pc(f.ate) - pc(f.de)}%"></i>{/each}
              {#each l.comps as c, n (c.id)}
                {const f = $derived(faixa(c))}
                {const ra = $derived(l.raias.get(c.id) ?? { raia: 0, de: 1 })}
                <button
                  class={['bloco', c.situacao, { atrasado: (c.situacao === 'marcado' || c.situacao === 'confirmado') && sessao.minuto > f.de + 5 }]}
                  style:left="{pc(f.de)}%"
                  style:width="calc({pc(f.ate) - pc(f.de)}% - 3px)"
                  style:top="{(ra.raia / ra.de) * 100}%"
                  style:height="{100 / ra.de}%"
                  style:--i={i + n}
                  style:--correu={correu(c)}
                  aria-label="{c.paciente.nome}, {horaDe(c.inicio, sessao.fuso)}, {NOME[c.situacao].toLowerCase()}"
                  title="{c.paciente.nome}, {horaDe(c.inicio, sessao.fuso)}. {NOME[c.situacao]}"
                  onclick={(e) => onabre(c, origemDe(e))}><span>{primeiro(c.paciente.nome)}</span></button>
              {/each}
            </div>
          {/each}
          {#if dentro}<div class="agora" style:left="{pc(sessao.minuto)}%" aria-hidden="true"><b>{hora(sessao.minuto)}</b></div>{/if}
        </div>
      </div>
    </div>
    <p class="legenda miudo" aria-hidden="true"><span class="atendimento">em atendimento</span><span class="chegou">na recepção</span><span class="confirmado">confirmou</span><span class="marcado">a confirmar</span><span class="finalizado">já foi</span></p>
  </section>
{/if}

<style>
  section {
    padding: 14px 20px 16px;
    min-width: 0;
  }
  .dia {
    display: grid;
    grid-template-columns: 128px minmax(0, 1fr);
    margin-top: 6px;
  }
  .um {
    grid-template-columns: minmax(0, 1fr);
  }
  .um .nomes {
    display: none;
  }
  .um .leito {
    height: 60px;
  }
  h2 small {
    margin-left: 10px;
    font-size: 13px;
    font-weight: 400;
    letter-spacing: 0;
  }
  .nomes {
    display: grid;
    align-content: start;
    gap: 8px;
    padding-top: 26px;
  }
  .nomes li {
    display: grid;
    align-content: center;
    height: var(--alvo-g);
    min-width: 0;
    padding-right: 12px;
  }
  .nomes b {
    font-weight: 600;
  }
  small {
    font-size: 12px;
    color: var(--tinta-2);
  }
  .rola-dia {
    overflow-x: auto;
    scrollbar-width: none;
    padding-bottom: 2px;
  }
  .leitos {
    position: relative;
    display: grid;
    gap: 8px;
    min-width: 660px;
    padding-top: 26px;
  }
  .horas {
    position: absolute;
    inset: 0;
  }
  .horas span {
    position: absolute;
    top: 0;
    bottom: 0;
    padding-left: 5px;
    border-left: 1px solid var(--linha);
    font-size: 12px;
    line-height: 18px;
    color: var(--tinta-3);
  }
  .horas span:last-child {
    padding: 0;
    text-indent: -20px;
  }
  .horas .perto {
    color: transparent;
  }
  .leito {
    position: relative;
    height: var(--alvo-g);
    border-radius: var(--r);
    background: color-mix(in srgb, var(--nevoa) 80%, transparent);
    overflow: hidden;
  }
  .fora {
    position: absolute;
    inset: 0 auto 0 auto;
    background: repeating-linear-gradient(-45deg, var(--linha) 0 1px, transparent 1px 7px), #fff;
  }
  .bloco {
    position: absolute;
    display: flex;
    align-items: center;
    padding: 0;
    container-type: size;
    border: 1px solid transparent;
    border-radius: var(--r);
    overflow: hidden;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    animation: sobe 460ms calc(var(--i) * 34ms) var(--curva) backwards;
    transition: filter 180ms, box-shadow 180ms;
  }
  .bloco span {
    position: relative;
    padding: 0 9px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @container (max-width: 62px) {
    .bloco span {
      padding: 0 4px;
      font-size: 12px;
      letter-spacing: -0.02em;
    }
  }
  @container (max-width: 36px) {
    .bloco span {
      padding: 0 1px;
    }
  }
  .bloco:hover {
    box-shadow: var(--sombra);
    z-index: 1;
  }
  .bloco:focus-visible {
    outline-offset: -3px;
  }
  .confirmado {
    background: #fff;
    border-color: var(--linha-forte);
  }
  .marcado {
    background: #fff;
    border: 1px dashed var(--tinta-3);
    color: var(--tinta-2);
  }
  .atrasado {
    border-color: var(--atencao);
    color: var(--atencao);
  }
  .chegou {
    background: var(--cor);
    border-color: var(--cor);
    color: var(--sobre-cor);
  }
  .atendimento {
    background: var(--suave);
    border-color: var(--cor);
    color: var(--link);
  }
  .bloco.atendimento::before {
    content: '';
    position: absolute;
    inset: 0;
    background: color-mix(in srgb, var(--cor) 24%, transparent);
    transform: scaleX(var(--correu));
    transform-origin: left;
    transition: transform 1s var(--curva);
  }
  .finalizado {
    background: var(--linha);
    color: var(--tinta-2);
    font-weight: 500;
  }
  .faltou {
    color: var(--tinta-3);
    text-decoration: line-through;
    background: #fff;
    border-color: var(--linha);
  }
  .agora {
    position: absolute;
    top: 20px;
    bottom: -2px;
    width: 2px;
    margin-left: -1px;
    border-radius: 2px;
    background: var(--ambar);
    pointer-events: none;
    transition: left 1s var(--curva);
  }
  .agora b {
    position: absolute;
    top: -20px;
    left: 50%;
    translate: -50% 0;
    padding: 1px 7px;
    border-radius: 5px;
    background: var(--ambar);
    color: var(--tinta);
    font-size: 11.5px;
    font-weight: 600;
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    margin-top: 12px;
  }
  .legenda span {
    background: none;
    border: 0;
    color: var(--tinta-2);
    font-weight: 400;
  }
  .legenda span::before {
    content: '';
    display: inline-block;
    width: 18px;
    height: 10px;
    margin-right: 6px;
    border: 1px solid var(--linha-forte);
    border-radius: 4px;
    background: #fff;
  }
  .legenda .marcado::before {
    border: 1px dashed var(--tinta-3);
  }
  .legenda .chegou::before {
    border-color: var(--cor);
    background: var(--cor);
  }
  .legenda .atendimento::before {
    border-color: var(--cor);
    background: color-mix(in srgb, var(--cor) 24%, #fff);
  }
  .legenda .finalizado::before {
    background: var(--linha);
  }
  @media (max-width: 760px) {
    section {
      padding: 12px 0 14px 14px;
    }
    header {
      padding-right: 8px;
    }
    .dia:not(.um) {
      grid-template-columns: 92px minmax(0, 1fr);
    }
    .leitos {
      min-width: 880px;
    }
    .legenda {
      padding-right: 12px;
    }
  }
</style>
