<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import { lugar } from './console';
  import { FUSO } from './dados';
  import Dia24 from './Dia24.svelte';
  import { resume, tamanho, tempoDe, type Marca, type SaudeInteira, type Sistema } from './sistema';

  /** Como está agora, o que aconteceu nas últimas 24 horas e o que segura o sistema de pé. Olha de novo a cada meio minuto. */
  type Aba = 'agora' | 'rotas' | 'disponibilidade' | 'maquina';
  const { aba, planos, onclinica }: { aba: Aba; planos: Plano[]; onclinica: (id: string) => void } = $props();
  let s = $state.raw<Sistema | null>(null);
  let sa = $state.raw<SaudeInteira | null>(null);
  let erro = $state('');
  async function olha(): Promise<void> {
    if (aba === 'rotas') return;
    try {
      if (aba === 'agora') s = await le<Sistema>('/plataforma/sistema');
      else sa = await le<SaudeInteira>('/plataforma/saude');
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  deTempos(olha, 30_000);
  const quando = (t: string): string => `${alta(diaFalado(partes(t, FUSO).dia, partes(s!.agora, FUSO).dia))}, ${horaDe(t, FUSO)}`;
  const mal = $derived(s?.alertas.some((a) => a.nivel === 'mal'));
  const MARCAS: { v: keyof Sistema['marcas']; t: string; bem: (m: Marca) => string; falta: string }[] = [
    { v: 'copia', t: 'Última cópia fora da máquina', bem: () => 'Saiu inteira', falta: 'Nenhuma ainda' },
    { v: 'prova', t: 'Última prova de que ela volta', bem: () => 'Voltou certa', falta: 'Nunca foi provada' },
    { v: 'vigia', t: 'Vigia da máquina', bem: (m) => (m.numero === null ? 'Tudo certo' : `Tudo certo, disco com ${m.numero}% em uso`), falta: 'Não está rodando' },
    { v: 'troca', t: 'Última troca de versão', bem: (m) => m.detalhe ?? 'Deu certo', falta: 'Nenhuma ainda' },
  ];
</script>

<Faixa><Abas nome="Sistema" opcoes={[{ v: 'agora', t: 'Agora' }, { v: 'rotas', t: 'Caminhos' }, { v: 'disponibilidade', t: 'Disponibilidade' }, { v: 'maquina', t: 'Banco e tarefas' }]} valor={aba} onmuda={(x) => (location.hash = x === 'agora' ? 'sistema' : `sistema/${x}`)} naFaixa /></Faixa>
{#if aba === 'rotas'}<div class="pagina-p">{#await import('./Rotas.svelte') then { default: Rotas }}<Rotas />{/await}</div>
{:else if aba !== 'agora'}<div class="pagina-p">{#if sa}{#if aba === 'maquina'}{#await import('./Maquina.svelte') then { default: Maquina }}<Maquina s={sa} />{/await}{:else}{#await import('./Disponibilidade.svelte') then { default: Disponibilidade }}<Disponibilidade s={sa} />{/await}{/if}{:else if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{:else}<Osso n={8} />{/if}</div>
{:else}<div class="pagina-p tudo">
  {#if erro && !s}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>
  {:else if !s}<Osso n={8} />
  {:else}
    <header class="agora">
      <h2 class={{ mal }}>{mal ? 'Precisa de alguém agora' : s.alertas.length ? 'No ar, com algo para olhar' : 'Tudo no ar'}</h2>
      <p class="apoio">{resume(s)}.{#if erro} <span class="erro">Sem notícia nova: {erro}</span>{/if}</p>
    </header>
    {#if s.alertas.length}<ul class="alertas" aria-live="polite">{#each s.alertas as a (a.regra + a.chave)}<li class={['sobe', a.nivel]}><span class="cresce"><b>{a.titulo}</b>{a.texto}</span>{#if a.incidente}<a class="bt" href="#alertas/{a.incidente}">Abrir</a>{:else if a.recurso}<a class="bt" href="#recursos/{a.recurso}">Ver o recurso</a>{/if}</li>{/each}</ul>{/if}

    <Dia24 {planos} />

    <section><h3>Servidores</h3>
      {#if s.servidores.length}<Tabela nome="Servidores">
        {#snippet alto()}<th>Servidor</th><th>Como está</th><th class="num larga">Telas</th><th class="num">Pedidos por minuto</th><th class="num">Resposta</th><th class="num larga">Banco</th><th class="num larga">Memória</th><th class="larga">Versão</th>{/snippet}
        {#snippet linhas()}{#each s!.servidores as v (v.servidor)}<tr><td class="um"><b>{v.servidor}</b></td><td class="dois">{#if v.calado_min >= 3}<span class="etiqueta critico">Calado há {v.calado_min} min</span>{:else}<span class="etiqueta feito">No ar</span>{/if}</td><td class="num larga">{v.telas}</td><td class="num tres">{v.pedidos}</td><td class="num quatro">{v.pedidos ? tempoDe(v.p95_ms) : ''}</td><td class="num larga">{tempoDe(v.banco_ms)}</td><td class="num larga">{v.memoria_mb === null ? '' : tamanho(v.memoria_mb)}</td><td class="larga apagado versao" title={v.versao}>{v.versao.slice(0, 12)}</td></tr>{/each}{/snippet}
      </Tabela>{:else}<p class="apoio">O primeiro número aparece um minuto depois de o servidor subir.</p>{/if}
    </section>

    <div class="dois-lados">
      <section class="bandeja"><header><h3>Banco e cópias</h3></header><div class="miolo"><dl>
        <div><dt>Banco</dt><dd>{tamanho(s.banco.tamanho_mb)}<small>{s.banco.conexoes} de {s.banco.cabem} conexões em uso</small></dd></div>
        {#each MARCAS as m (m.v)}{const x = $derived(s!.marcas[m.v])}<div><dt>{m.t}</dt><dd class={{ ruim: x && !x.certo }}>{x ? (x.certo ? m.bem(x) : (x.detalhe ?? 'Falhou')) : m.falta}{#if x}<small>{quando(x.quando)}</small>{/if}</dd></div>{/each}
      </dl></div></section>
      <section class="bandeja"><header><h3>Onde falhou nas últimas 24 horas</h3></header><div class="miolo">
        {#if s.falhas.length}<ul class="falhas">{#each s.falhas as f (f.rota)}<li><a class="corta" href={lugar('registros', { rota: f.rota, nivel: 'erro' })}>{f.rota}</a><span>{plural(f.quantas, 'vez', 'vezes')}</span><small>{horaDe(f.ultima, FUSO)}</small></li>{/each}</ul>
        {:else}<p class="vazia">Nenhum pedido falhou. Quando falhar, aparece aqui o caminho, sem dado de paciente.</p>{/if}
      </div></section>
    </div>

    {#if s.movimento.length}<section><h3>Movimento das clínicas em 24 horas</h3>
      <Tabela nome="Movimento das clínicas">
        {#snippet alto()}<th>Clínica</th><th>Agora</th><th class="num">Pessoas hoje</th><th class="num">Pedidos</th><th class="num">Falhas</th>{/snippet}
        {#snippet linhas()}{#each s!.movimento as m (m.id)}<tr><td class="um"><button class="trecho" onclick={() => onclinica(m.id)}>{m.nome}</button></td><td class="dois">{m.agora ? 'Em uso' : ''}</td><td class="num tres">{m.pessoas}</td><td class="num larga">{m.pedidos.toLocaleString('pt-BR')}</td><td class={['num quatro', { ruim: m.falhas }]}>{m.falhas || ''}</td></tr>{/each}{/snippet}
      </Tabela></section>{/if}
  {/if}
</div>{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 22px;
  }
  .agora h2 {
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .agora .mal {
    color: var(--critico);
  }
  .agora p {
    margin-top: 4px;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  .bandeja h3 {
    margin: 0;
    font-size: 13.5px;
  }
  b {
    font-weight: 600;
  }
  .alertas {
    display: grid;
    gap: 8px;
  }
  .alertas li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .alertas .mal {
    background: var(--critico-suave);
  }
  .alertas b {
    display: block;
    color: var(--atencao);
  }
  .alertas .mal b {
    color: var(--critico);
  }
  .dois-lados {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
    gap: 16px;
  }
  dl {
    margin: 0;
  }
  dl > div,
  .falhas li {
    display: grid;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    padding: 7px 14px;
  }
  dl > div {
    grid-template-columns: 150px minmax(0, 1fr);
  }
  .falhas li {
    grid-template-columns: minmax(0, 1fr) auto 42px;
  }
  dl > div + div,
  .falhas li + li {
    border-top: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    margin: 0;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ruim {
    color: var(--critico);
    font-weight: 550;
  }
  .falhas a:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .bandeja > .miolo {
    padding: 0;
  }
  .vazia {
    padding: 14px;
    color: var(--tinta-2);
  }
  @media (max-width: 900px) {
    .dois-lados {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  /* No dedo a área de toque cresce e a linha fica do mesmo tamanho. */
  @media (pointer: coarse) {
    .falhas a {
      margin-block: -12px;
      padding-block: 12px;
    }
  }
</style>
