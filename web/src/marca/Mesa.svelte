<script lang="ts">
  import type { Marca } from '../gestao/tipos';
  import { legivel } from '../nucleo/cor';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Selo from '../pecas/Selo.svelte';

  /** A marca posta à mesa: a tela, o papel e o celular juntos. Tocar em um traz para a frente. */
  const { m }: { m: Marca } = $props();
  type Coisa = 'tela' | 'papel' | 'celular';
  let frente = $state<Coisa>('tela');
  const COISAS: { v: Coisa; t: string }[] = [{ v: 'tela', t: 'Tela da equipe' }, { v: 'papel', t: 'Papel' }, { v: 'celular', t: 'Celular do paciente' }];
  /** Quem não está na frente fica dos lados, sempre na mesma ordem. */
  const lugar = (c: Coisa): string => (c === frente ? 'frente' : COISAS.filter((x) => x.v !== frente)[0]!.v === c ? 'esq' : 'dir');
  const c = $derived({ ...sessao.clinica!, nome: m.nome || 'Clínica', logo: m.logo } as Clinica);
  const traz = (x: Coisa) => (): void => void (frente = x);
</script>

<div class="palco" style:--cor={m.cor} style:--suave={m.suave} style:--link={legivel(m.cor, m.suave)}>
  <Segmento nome="O que ver na frente" opcoes={COISAS} valor={frente} onmuda={(x) => (frente = x)} />
  <!-- As três peças são figura: quem usa teclado escolhe no controle de cima. -->
  <div class="mesa">
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class={['peca tela', lugar('tela')]} aria-hidden={frente !== 'tela'} onclick={traz('tela')}>
      <aside><span class="linha"><Selo clinica={c} t={26} /><b class="corta">{c.nome}</b></span>
        {#each [['casa', 'Hoje'], ['agenda', 'Agenda'], ['pessoa', 'Pacientes'], ['receita', 'Documentos']] as const as [i, t], k (t)}<span class={['item', { vez: k === 1 }]}><Icone nome={i} t={14} />{t}</span>{/each}
        {#if m.selo}<span class="feito"><Gota t={11} />feito com silvea</span>{/if}</aside>
      <div class="dia"><b>Hoje</b><span class="mais">Agendar</span>
        {#each [['10:20', 'Nair Coelho', 'em consulta', 1], ['11:00', 'Raul Pimenta', 'chegou', 0], ['11:40', 'Encaixe', 'livre', 0]] as const as [h, n, s, v] (h)}<span class={['hora', { vez: v }]}><i>{h}</i><b>{n}</b><small>{s}</small></span>{/each}
        <span class="lig">Ver o dia inteiro</span></div>
    </div>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class={['peca papel', lugar('papel')]} aria-hidden={frente !== 'papel'} onclick={traz('papel')}>
      <header><Selo clinica={c} t={34} /><span class="cresce"><b>{c.nome}</b>{#if m.subtitulo}<small>{m.subtitulo}</small>{/if}</span></header>
      <h3>Declaração de comparecimento</h3>
      <p>Declaro, para os devidos fins, que <b>Nair Coelho</b> esteve nesta clínica no dia {diaCheio(sessao.hoje)}, das 10:20 às 11:00.</p>
      <div class="ass">Dra. Marina Falcão</div>
      <footer>{#if m.endereco || m.cnpj || m.cnes}{[m.endereco, m.cnpj && `CNPJ ${m.cnpj}`, m.cnes && `CNES ${m.cnes}`].filter(Boolean).join(' · ')}{:else}<em>Endereço e CNPJ saem aqui</em>{/if}</footer>
    </div>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class={['peca cel', lugar('celular')]} aria-hidden={frente !== 'celular'} onclick={traz('celular')}>
      <span class="linha"><Selo clinica={c} t={24} /><b class="corta">{c.nome}</b></span>
      <h3>Olá, Nair</h3><p>Sua consulta é segunda, às 10:20, com a Dra. Marina.</p>
      <span class="sim">Vou, sim</span><span class="nao">Preciso remarcar</span>
      {#if m.selo}<span class="feito"><Gota t={11} />feito com silvea</span>{/if}
    </div>
  </div>
</div>

<style>
  .palco {
    display: grid;
    gap: 18px;
    justify-items: center;
    padding: 20px;
    border-radius: 24px;
    background: color-mix(in srgb, var(--suave) 60%, var(--nevoa));
    overflow: hidden;
    transition: background-color 400ms;
  }
  .mesa {
    position: relative;
    width: 100%;
    height: 580px;
  }
  .peca {
    position: absolute;
    top: 50%;
    left: 50%;
    overflow: hidden;
    border-radius: 16px;
    background: #fff;
    box-shadow: 0 30px 70px -30px rgb(27 23 18 / 42%), 0 2px 8px rgb(27 23 18 / 8%);
    transition: transform 620ms var(--curva), filter 400ms;
    cursor: pointer;
  }
  .frente {
    z-index: 3;
    transform: translate(-50%, -50%);
    cursor: default;
  }
  .esq {
    z-index: 1;
    transform: translate(-50%, -50%) translate(-292px, -72px) rotate(-6deg) scale(0.64);
  }
  .dir {
    z-index: 2;
    transform: translate(-50%, -50%) translate(292px, 74px) rotate(6deg) scale(0.64);
  }
  .esq:hover,
  .dir:hover {
    filter: brightness(1.02);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
  }
  .tela {
    display: grid;
    grid-template-columns: 138px 1fr;
    width: 540px;
    height: 350px;
    font-size: 13px;
  }
  .tela aside {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: 16px 10px 12px;
    border-right: 1px solid var(--linha);
  }
  .tela aside .linha {
    gap: 8px;
    margin-bottom: 12px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 8px 9px;
    border-radius: 9px;
  }
  .item.vez {
    background: var(--suave);
    color: var(--link);
    font-weight: 600;
  }
  .feito {
    display: flex;
    align-items: center;
    gap: 5px;
    margin-top: auto;
    color: var(--tinta-2);
    font-size: 11px;
  }
  .dia {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 10px;
    align-content: start;
    align-items: center;
    padding: 18px;
  }
  .dia > b {
    font-size: 21px;
    letter-spacing: -0.02em;
  }
  .mais {
    padding: 8px 14px;
    border-radius: 10px;
    background: var(--tinta);
    color: #fff;
    font-weight: 600;
  }
  .hora {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: 50px 1fr auto;
    align-items: center;
    padding: 13px 14px;
    border: 1px solid var(--linha);
    border-radius: 12px;
  }
  .hora.vez {
    border-color: var(--cor);
    background: var(--suave);
  }
  i {
    font-style: normal;
    color: var(--tinta-2);
  }
  .lig {
    color: var(--link);
    font-weight: 500;
  }
  .papel {
    display: flex;
    flex-direction: column;
    width: 346px;
    height: 488px;
    padding: 28px;
    border-radius: 4px;
    font-size: 12.5px;
    line-height: 1.55;
  }
  .papel header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-bottom: 14px;
    border-bottom: 2px solid var(--cor);
  }
  .papel header b {
    font-size: 16px;
  }
  .papel header small {
    line-height: 1.3;
  }
  h3 {
    margin: 26px 0 12px;
    font-size: 16px;
  }
  .ass {
    margin: auto auto 26px;
    padding: 8px 30px 0;
    border-top: 1px solid var(--tinta);
  }
  footer {
    padding-top: 10px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 10.5px;
    text-align: center;
  }
  em {
    font-style: normal;
    color: var(--atencao);
  }
  .cel {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 238px;
    height: 460px;
    padding: 26px 18px 16px;
    border: 7px solid var(--tinta);
    border-radius: 34px;
    font-size: 14px;
  }
  .cel .linha {
    gap: 8px;
  }
  .cel h3 {
    margin: 26px 0 0;
    font-size: 24px;
  }
  .sim,
  .nao {
    padding: 13px;
    border-radius: 12px;
    font-weight: 600;
    text-align: center;
  }
  .sim {
    margin-top: 14px;
    background: var(--tinta);
    color: #fff;
  }
  .nao {
    border: 1px solid var(--linha-forte);
    color: var(--link);
  }
  @media (max-width: 620px) {
    .palco {
      margin: 0 -16px;
      padding: 16px 8px;
      border-radius: 0;
    }
    .mesa {
      height: 430px;
    }
    .frente {
      transform: translate(-50%, -50%) scale(0.86);
    }
    .tela.frente {
      transform: translate(-50%, -50%) scale(0.66);
    }
    .esq {
      transform: translate(-50%, -50%) translate(-150px, -90px) rotate(-7deg) scale(0.42);
    }
    .dir {
      transform: translate(-50%, -50%) translate(150px, 90px) rotate(7deg) scale(0.42);
    }
  }
</style>
