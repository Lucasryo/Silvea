<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { ia } from '../ia/pede.svelte';
  import type { Feito, Situacao } from '../ia/tipos';
  import { busca, le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pin from '../pecas/Pin.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** Tudo que a IA fez aqui: o que saiu, o que voltou e o que cada pessoa fez com aquilo. Quem cuida liga, põe limite e desliga. */
  const f = new Fonte(async () => {
    const [, l] = await Promise.all([ia.busca(), le<{ itens: Feito[]; cursor: string | null }>('/ia/pedidos')]);
    return l;
  });
  const s = $derived(ia.s);
  const cuida = $derived(sessao.pode('ConfigurarModulos'));
  onMount(() => {
    void f.busca();
    return vigia(['ia'], () => void f.busca());
  });
  let mais = $state.raw<Feito[]>([]);
  let cursor = $state<string | null>(null);
  $effect(() => {
    mais = [];
    cursor = f.dado?.cursor ?? null;
  });
  async function vaiAlem(): Promise<void> {
    try {
      const r = await le<{ itens: Feito[]; cursor: string | null }>(`/ia/pedidos${busca({ cursor })}`);
      mais = [...mais, ...r.itens];
      cursor = r.cursor;
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const dias = $derived(Object.entries(Object.groupBy([...(f.dado?.itens ?? []), ...mais], (x) => partes(x.criado_em, sessao.fuso).dia)) as [string, Feito[]][]);
  const porCento = $derived(s?.sugeridas ? Math.round((s.aceitas / s.sugeridas) * 100) : null);
  const custo = (n: number): string => (n ? `US$ ${(n / 1e6).toLocaleString('pt-BR', { minimumFractionDigits: 2, maximumFractionDigits: n < 10_000 ? 4 : 2 })}` : '');
  const FEZ: Record<Feito['assunto'], string> = { organiza: 'Organizou anotações', numeros: 'Achou um relatório', conversa: 'Leu um pedido ao Assistente' };
  /** Cada clínica lê só do que ela usa: no plano sem as anotações, a IA só lê o pedido difícil. */
  const PARTES = $derived([
    { m: 'ia_conversa', sai: 'O pedido ao Assistente, com nome, telefone e documento trocados por marcas, e a lista da equipe e dos tipos de atendimento.', onde: 'no Assistente' },
    { m: 'ia_escrita', sai: `As anotações que a pessoa mandar organizar, com a idade do ${pal.um}.`, onde: 'no atendimento' },
    { m: 'ia_numeros', sai: 'As perguntas sobre relatórios.', onde: 'nos relatórios' },
  ].filter((x) => sessao.tem(x.m)));
  const ouve = $derived(sessao.tem('consulta_falada'));
  function fim(x: Feito): string {
    if (x.situacao === 'falhou') return x.erro ?? 'Não deu certo';
    if (x.situacao === 'indo') return 'Trabalhando';
    if (x.assunto === 'conversa') return x.total ? 'Entendeu' : 'Não entendeu';
    if (x.assunto === 'numeros') return x.aceitos ? 'Abriu' : x.total ? 'Voltou atrás' : 'Não achou';
    if (x.aceitos === null) return `Sugeriu ${plural(x.total, 'linha', 'linhas')}, ninguém usou`;
    return x.aceitos === 0 ? `Sugeriu ${x.total}, desfeito` : `${x.aceitos} de ${plural(x.total, 'linha entrou', 'linhas entraram')}`;
  }

  let pop = $state.raw<{ q: 'liga' | 'teto' | 'desliga'; de: Origem } | null>(null);
  let teto = $state(1000);
  const abre = (q: 'liga' | 'teto' | 'desliga') => (e: MouseEvent): void => {
    teto = s?.teto ?? 1000;
    pop = { q, de: origemDe(e) };
  };
  async function acorda(aceita: boolean, pin: string): Promise<void> {
    ia.s = await pede<Situacao>('PUT', '/ia/acordo', { aceita, teto, pin });
  }
</script>

<div class="pagina pilha">
  {#if s}
    <Grupo titulo="A IA nesta clínica" sub="Ela sugere, a pessoa escolhe, e nada entra sozinho">
      {#if !s.cabeca}<Item nome="Este servidor ainda não tem IA" diz="Quem instala o sistema põe a chave do fornecedor. Até lá, os botões não aparecem para ninguém." />{/if}
      <Item nome={s.acordo?.aceita ? 'Ligada' : 'Desligada'} diz={s.acordo ? `Por ${s.acordo.por}, ${diaLongo(partes(s.acordo.quando, sessao.fuso).dia)}` : 'Ninguém decidiu ainda'}>
        {#if cuida}{#if s.acordo?.aceita}<button class="bt" onclick={abre('desliga')}>Desligar</button>{:else}<button class="bt tinta" disabled={!s.cabeca} onclick={abre('liga')}>Ligar</button>{/if}{/if}
      </Item>
      {#if s.acordo?.aceita}
        <Item nome="{s.usados} de {s.teto.toLocaleString('pt-BR')} usos neste mês" diz="{s.custo ? `${custo(s.custo)} até agora` : 'Sem custo até agora'}{porCento === null ? '' : `. ${porCento}% das linhas sugeridas entraram`}">
          <span class="tubo" role="img" aria-label="{Math.round((s.usados / Math.max(1, s.teto)) * 100)}% do limite"><i class={{ cheio: s.usados >= s.teto * 0.9 }} style:--v="{Math.min(100, (s.usados / Math.max(1, s.teto)) * 100)}%"></i></span>
          {#if cuida}<button class="bt" onclick={abre('teto')}>Mudar o limite</button>{/if}
        </Item>
      {/if}
      {#if ouve}<Item nome={s.ouvido ? `Pronta para ouvir ${pal.ato === 'sessão' ? 'sessões' : 'consultas'}` : `Ainda não ouve ${pal.ato === 'sessão' ? 'sessões' : 'consultas'}`} diz={s.ouvido ? `O som vira texto no nosso servidor e some na hora. Só com o sim do ${pal.dono}.` : 'Falta o servidor que transforma som em texto.'} />{/if}
    </Grupo>
  {/if}

  {#if dias.length}
    <Tabela nome="Pedidos à IA">
      {#snippet alto()}<th>Hora</th><th>O que fez</th><th class="larga">Para quem</th><th class="larga">O que saiu daqui</th><th>No que deu</th>{#if cuida}<th class="larga num">Custo</th>{/if}{/snippet}
      {#snippet linhas()}
        {#each dias as [dia, itens] (dia)}
          <tr class="dia"><td class="inteira" colspan={cuida ? 6 : 5}>{dia === sessao.hoje ? 'Hoje' : alta(diaLongo(dia))}</td></tr>
          {#each itens as x (x.id)}
            <tr><td class="dois apagado">{horaDe(x.criado_em, sessao.fuso)}</td><td class="um"><span class="nome">{FEZ[x.assunto]}</span></td><td class="larga">{x.quem}</td><td class="larga apagado saiu">{alta(x.saiu.join(', '))}</td><td class={['tres', { ruim: x.situacao === 'falhou' }]}>{fim(x)}</td>{#if cuida}<td class="larga num">{custo(x.custo)}</td>{/if}</tr>
          {/each}
        {/each}
      {/snippet}
    </Tabela>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else if f.dado && s?.acordo?.aceita}<Vazio titulo="Nenhum pedido ainda" texto="Quando alguém pedir ajuda {PARTES.map((x) => x.onde).join(' ou ')}, cada pedido aparece aqui, com o que saiu daqui.">{#if cuida}<button class="bt" onclick={() => rota.vai('/modulos')}>Escolher quem usa</button>{/if}</Vazio>{/if}
  {#if cursor}<button class="bt mais" onclick={() => void vaiAlem()}>Mostrar mais</button>{/if}
</div>

{#snippet limite()}
  <label class="campo"><span>Usos por mês, no máximo</span><input class="entrada" type="number" min="0" max="1000000" step="100" inputmode="numeric" bind:value={teto} /></label>
{/snippet}

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {const some = (): void => void (pop === x && (pop = null))}
    {#if x.q === 'liga'}
      <Pop capa="regra" titulo="O que muda ao ligar" de={x.de} largura={460} onfecha={some}>
        {#snippet children(fecha)}
          <div class="pilha">
            <div class="lados">
              <div class="sobe"><b>Sai daqui</b>{#each PARTES as x (x.m)}<p>{x.sai}</p>{/each}</div>
              <div class="sobe fica" style:--i={1}><b>Fica aqui</b><p>Nome, documento, telefone, e-mail do {pal.um}{ouve ? `, o som da ${pal.ato}` : ''} e os números da clínica.</p></div>
            </div>
            <p class="apoio">O fornecedor da IA pode guardar o que recebe por até 30 dias, por segurança. Fale com quem cuida dos dados da clínica antes de ligar.</p>
            {@render limite()}
            <Pin acao="Ligar a IA" onassina={async (pin) => { await acorda(true, pin); fecha(); festa.mostra('A IA está ligada', 'Agora escolha em Recursos quem usa'); }} />
          </div>
        {/snippet}
      </Pop>
    {:else if x.q === 'teto'}
      <Pop capa="grafico" titulo="Limite do mês" sub="Chegou no limite, ela para até o mês virar." de={x.de} largura={340} onfecha={some}>
        {#snippet children(fecha)}<div class="pilha">{@render limite()}<Pin acao="Guardar" onassina={async (pin) => { await acorda(true, pin); fecha(); avisos.mostra('Limite guardado'); }} /></div>{/snippet}
      </Pop>
    {:else}
      <Pop titulo="Desligar a IA" sub="Os botões somem na hora. O que já entrou nas fichas fica, e este histórico também." de={x.de} largura={360} onfecha={some}>
        {#snippet children(fecha)}<Pin acao="Desligar" foco onassina={async (pin) => { await acorda(false, pin); fecha(); avisos.mostra('A IA está desligada'); }} />{/snippet}
      </Pop>
    {/if}
  {/key}
{/if}

<style>
  b {
    font-weight: 600;
  }
  .tubo {
    width: 120px;
    height: 8px;
    border-radius: 4px;
    background: var(--bandeja);
    overflow: hidden;
  }
  .tubo i {
    display: block;
    width: max(4px, var(--v));
    height: 100%;
    border-radius: 4px;
    background: var(--cor);
    transition: width 600ms var(--curva);
  }
  .tubo .cheio {
    background: var(--atencao);
  }
  .saiu {
    max-width: 260px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ruim {
    color: var(--atencao);
  }
  .mais {
    justify-self: center;
  }
  .lados {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .lados > div {
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13px;
    line-height: 1.45;
  }
  .lados p + p {
    margin-top: 6px;
  }
  .lados .fica {
    background: var(--feito-suave);
  }
  @media (max-width: 560px) {
    .tubo {
      display: none;
    }
  }
</style>
