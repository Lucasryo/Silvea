<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaDaSemana, diaFalado, hora, partes, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Logo from '../pecas/Logo.svelte';
  import type { Casa } from './passos';

  /** A agenda da clínica se montando enquanto a pessoa responde. Só mostra o que já existe: o que falta é tracejado. */
  const { casa, vivo }: { casa: Casa; vivo: { nome: string; lugar: string } } = $props();
  const atendem = $derived(casa.atendem.filter((a) => a.ativo).slice(0, 3));
  const sobra = $derived(casa.atendem.filter((a) => a.ativo).length - atendem.length);
  const precos = $derived(casa.tipos.filter((t) => t.ativo && t.preco !== null));
  const quando = $derived(casa.marcado ? partes(casa.marcado.inicio, sessao.fuso) : null);
  // Sem horário marcado, o próximo dia em que a clínica abre.
  const dia = $derived(quando?.dia ?? [0, 1, 2, 3, 4, 5, 6].map((n) => somaDias(sessao.hoje, n)).find((d) => casa.horarios?.dias.some((a) => a.dia === diaDaSemana(d))) ?? sessao.hoje);
  const aberta = $derived(casa.horarios?.dias.find((a) => a.dia === diaDaSemana(dia)) ?? { de_min: 480, ate_min: 1080 });
  const de = $derived(Math.floor(aberta.de_min / 60) * 60);
  const ate = $derived(Math.max(Math.ceil(aberta.ate_min / 60) * 60, de + 240));
  const horas = $derived(Array.from({ length: (ate - de) / 60 + 1 }, (_, i) => de + i * 60).filter((_, i, l) => l.length < 9 || i % 2 === 0));
  const y = (m: number): number => ((m - de) / (ate - de)) * 100;
  const cartao = $derived.by(() => {
    const m = casa.marcado;
    if (!m || !quando) return null;
    const c = atendem.findIndex((a) => a.id === m.profissional_id);
    return c < 0 ? null : { c, y: y(quando.min), h: Math.max(11, y(quando.min + (Date.parse(m.fim) - Date.parse(m.inicio)) / 60_000) - y(quando.min)), nome: m.paciente.nome, hora: hora(quando.min) };
  });
</script>

<div class="bandeja" role="img" aria-label="Como a agenda está ficando: {vivo.nome || 'clínica sem nome'}, {plural(casa.atendem.filter((a) => a.ativo).length, 'pessoa atende', 'pessoas atendem')}, {plural(precos.length, 'preço', 'preços')}, {plural(casa.pacientes, pal.um, pal.uns)}.">
  <div class="folha" aria-hidden="true">
    <header><Logo t={16} /><p><b class={{ falta: !vivo.nome }}>{vivo.nome || 'Nome da clínica'}</b><small class={['corta', { falta: !vivo.lugar }]}>{vivo.lugar || 'Endereço'}</small></p></header>
    <p class="dia">{alta(diaFalado(dia, sessao.hoje))}</p>
    <div class="colunas" style:--n={Math.max(1, atendem.length)}>
      {#each atendem as a, i (a.id)}<span class="quem surge" style:--pasta="var(--pasta-{(i % 8) + 1})"><i></i><em class="corta">{a.curto}</em></span>{:else}<span class="quem falta">Quem atende</span>{/each}
    </div>
    <div class="grade" style:--n={Math.max(1, atendem.length)}>
      {#each horas as h (h)}<span class="hora" style:top="{y(h)}%">{hora(h)}</span><i class="risco" style:top="{y(h)}%"></i>{/each}
      <div class="corpo">
        {#each atendem as a, i (a.id)}<div class="col surge" style:--pasta="var(--pasta-{(i % 8) + 1})" style:top="{y(aberta.de_min)}%" style:bottom="{100 - y(aberta.ate_min)}%" style:left="{(i / atendem.length) * 100}%" style:width="{100 / atendem.length}%"></div>{:else}<div class="col vazia"></div>{/each}
        {#if cartao}<div class="cartao-novo" style:--pasta="var(--pasta-{(cartao.c % 8) + 1})" style:top="{cartao.y}%" style:min-height="{cartao.h}%" style:left="{(cartao.c / atendem.length) * 100}%" style:width="{100 / atendem.length}%"><span><b class="corta">{cartao.nome}</b>{cartao.hora}</span></div>{/if}
      </div>
    </div>
    <footer><span class={{ falta: !precos.length }}>{precos.length ? `${precos[0]!.nome} ${reais(precos[0]!.preco!)}${precos.length > 1 ? ` e mais ${precos.length - 1}` : ''}` : 'Preços'}</span><span class={{ falta: !casa.pacientes }}>{casa.pacientes ? `${casa.mais ? 'Mais de ' : ''}${plural(casa.pacientes, pal.um, pal.uns)}` : pal.Uns}</span></footer>
  </div>
  {#if sobra > 0}<p class="miudo">E mais {sobra} na agenda.</p>{/if}
</div>

<style>
  .bandeja {
    padding: 6px;
  }
  .folha {
    padding: 14px 14px 12px;
    border-radius: calc(var(--r-g) - 5px);
    background: var(--papel);
    box-shadow: var(--sombra-p);
    font-size: 12px;
  }
  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 14px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--linha);
  }
  header p {
    min-width: 0;
    text-align: right;
  }
  header b,
  header small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  header b {
    font-size: 13px;
  }
  small {
    color: var(--tinta-2);
    font-size: 11.5px;
  }
  /* O que ainda não existe é só o lugar dele. */
  .falta {
    color: var(--tinta-3);
    font-weight: 400;
  }
  .dia {
    padding: 10px 0 6px;
    font-weight: 600;
  }
  .colunas {
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    margin-left: 40px;
  }
  .quem {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    padding: 4px 6px;
  }
  .quem i {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 2px;
    background: var(--pasta);
  }
  em {
    font-style: normal;
    font-weight: 550;
  }
  .grade {
    position: relative;
    height: 300px;
    margin: 8px 0 14px;
  }
  .hora {
    position: absolute;
    left: 0;
    color: var(--tinta-3);
    font-size: 11px;
    transform: translateY(-50%);
    transition: top 320ms var(--curva);
  }
  .risco {
    position: absolute;
    right: 0;
    left: 40px;
    height: 1px;
    background: var(--linha);
    transition: top 320ms var(--curva);
  }
  .corpo {
    position: absolute;
    inset: 0 0 0 40px;
  }
  .col {
    position: absolute;
    border: solid var(--papel);
    border-width: 0 2px;
    border-radius: 6px;
    background: color-mix(in srgb, var(--pasta) 7%, transparent);
    transition: top 320ms var(--curva), bottom 320ms var(--curva), left 320ms var(--curva), width 320ms var(--curva);
  }
  .vazia {
    inset: 0;
    border: 1px dashed var(--linha-forte);
    background: none;
  }
  .cartao-novo {
    position: absolute;
    padding: 0 4px;
    animation: pousa 520ms var(--curva) backwards;
  }
  .cartao-novo span {
    display: flex;
    gap: 7px;
    height: 100%;
    padding: 4px 7px;
    border-left: 3px solid var(--pasta);
    border-radius: 5px;
    background: color-mix(in srgb, var(--pasta) 14%, var(--papel));
    box-shadow: var(--sombra-p);
  }
  @keyframes pousa {
    from {
      opacity: 0;
      transform: translateY(-46px) scale(1.06);
    }
  }
  footer {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--linha);
    font-weight: 550;
  }
  .miudo {
    padding: 8px 10px 4px;
  }
</style>
