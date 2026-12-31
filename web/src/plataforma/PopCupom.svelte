<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { leReais, reais } from '../nucleo/dinheiro';
  import { diaCurto, partes } from '../nucleo/tempo';
  import type { Dia, Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { zap } from './abertura';
  import { com, quanto, recadoDoCupom, usos, type Cupom, type Cupons } from './cupons';
  import { FUSO } from './dados';
  import { doSite as doSiteDe } from './noSite';
  import { posso } from './posso.svelte';

  /** Um cupom. Ao criar, o preço de cada plano aparece antes de valer. Criado, o desconto não muda mais: quem viu, viu aquele. */
  interface Props { c: Cupom | null; planos: Plano[]; link: string; porta: Cupons['porta']; de?: Origem | undefined; onfecha: () => void; onmudou: (c: Cupom) => void; onclinica: (id: Id) => void }
  const { c, planos, link, porta, de, onfecha, onmudou, onclinica }: Props = $props();
  const manda = $derived(posso('cobranca'));
  let codigo = $state('');
  let tipo = $state<'cento' | 'valor'>('cento');
  let menos = $state('20');
  let meses = $state(3);
  // svelte-ignore state_referenced_locally
  let ate = $state<Dia | null>(c?.vale_ate ?? null);
  // svelte-ignore state_referenced_locally
  let vagas = $state(c?.usos_ate?.toString() ?? '');
  let erro = $state('');
  let indo = $state(false);
  const hoje = partes(Date.now(), FUSO).dia;
  const d = $derived({ por_cento: tipo === 'cento' ? Number(menos.replace('%', '')) || 0 : null, valor: tipo === 'valor' ? (leReais(menos) ?? 0) : null, meses });
  const certo = $derived(codigo.length > 2 && meses > 0 && (d.por_cento === null ? (d.valor ?? 0) > 0 : d.por_cento > 0 && d.por_cento <= 90));
  const doSite = $derived(doSiteDe(planos).filter((p) => p.preco > 0));
  const contas = $derived(doSite.map((p) => ({ ...p, com: com(p.preco, c ?? d) })));
  const url = $derived(c ? link + c.codigo : '');
  const mexeu = $derived(c && (ate !== c.vale_ate || vagas !== (c.usos_ate?.toString() ?? '')));
  const n = $derived(vagas.trim() ? Number(vagas) : null);

  async function manda_(jeito: 'POST' | 'PUT', corpo: object, disse: string): Promise<void> {
    indo = true;
    erro = '';
    try {
      const r = await pede<Cupom>(jeito, `/plataforma/cupons${c ? `/${c.id}` : ''}`, corpo, { repete: false });
      avisos.mostra(disse);
      onmudou(r);
    } catch (e) {
      erro = ehErro(e, 'versao_antiga') ? 'Alguém mexeu neste cupom agora. Feche e abra de novo.' : recado(e);
    }
    indo = false;
  }
  const cria = (e: SubmitEvent): void => {
    e.preventDefault();
    void manda_('POST', { codigo, ...d, vale_ate: ate, usos_ate: n }, `Cupom ${codigo} criado.`);
  };
  const muda = (parado: boolean, disse: string): void => void manda_('PUT', { versao: c!.versao, vale_ate: ate, usos_ate: n, parado }, disse);
  const copia = (t: string): Promise<void> => navigator.clipboard.writeText(t).then(() => avisos.mostra('Link copiado.'), () => avisos.ruim('O navegador não deixou copiar.'));
</script>

{#snippet prazo()}
  <div class="dois">
    <div class="campo"><span>Aceito até</span><div class="linha"><Data nome="Último dia do cupom" valor={ate} min={hoje} dica="Sem prazo" curto onmuda={(x) => (ate = x)} />{#if ate}<button type="button" class="bt solto" onclick={() => (ate = null)}>Sem prazo</button>{/if}</div></div>
    <label class="campo"><span>Quantas clínicas</span><input class="entrada" type="number" min="1" max="10000" placeholder="Sem limite" bind:value={() => vagas, (x) => (vagas = x === null || x === undefined ? '' : String(x))} /></label>
  </div>
{/snippet}
{#snippet precos()}
  {#if contas.length}<dl>{#each contas as p (p.id)}<div><dt>{p.nome}</dt><dd>{#if p.com === null}<small>Não vale neste preço</small>{:else}<s><span class="so-leitor">De </span>{reais(p.preco)}</s> <b>{reais(p.com)}</b>{/if}</dd></div>{/each}</dl>
  {:else}<p class="apoio">Os planos do site ainda estão sem preço. Ponha em Planos, e o desconto aparece aqui.</p>{/if}
{/snippet}

<Pop capa={c ? undefined : 'preco'} titulo={c ? c.codigo : 'Criar cupom'} sub={c ? `${quanto(c)}. ${usos(c)}.` : 'Quem digita paga menos por um tempo. Depois, o preço cheio volta sozinho.'} tipo={c ? 'lado' : 'centro'} {de} largura={c ? 400 : 480} {onfecha}>
  {#if !c}
    <form class="pilha" onsubmit={cria}>
      <label class="campo"><span>Código</span><input class="entrada codigo" required maxlength="20" autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="VERAO20" data-foco value={codigo} oninput={(e) => { codigo = e.currentTarget.value.normalize('NFD').replace(/[^a-z0-9]/gi, '').toUpperCase(); e.currentTarget.value = codigo; }} /></label>
      <div class="dois">
        <div class="campo"><span id="menos">Quanto a menos por mês</span><div class="juntos"><input class="entrada" aria-labelledby="menos" required inputmode="decimal" maxlength="12" bind:value={menos} /><Segmento nome="Em quê" opcoes={[{ v: 'cento', t: '%' }, { v: 'valor', t: 'R$' }]} valor={tipo} onmuda={(x) => { tipo = x; menos = ''; }} /></div></div>
        <label class="campo"><span>Por quantos meses</span><input class="entrada" type="number" min="1" max="36" required bind:value={meses} /></label>
      </div>
      {@render prazo()}
      {@render precos()}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo || !certo}>Criar o cupom</button>
    </form>
  {:else}
    <div class="pilha">
      {#if c.estado === 'vale'}
        <p class="link">{url}</p>
        {#if porta !== 'aberta'}<p class="apoio">A porta está {porta === 'fila' ? 'por pedido' : 'fechada'}: o link só abre conta na hora depois que ela for aberta, em Abertura. Em Meu plano o código já serve.</p>{/if}
        <div class="linha"><a class="bt tinta cresce" data-foco href={zap(recadoDoCupom(c, url))} target="_blank" rel="noreferrer">Mandar pelo WhatsApp</a><button class="bt" onclick={() => copia(url)}>Copiar o link</button></div>
      {/if}
      {@render precos()}
      {#if c.clinicas.length}<section><h3>Quem usou</h3><ul>{#each c.clinicas as k (k.id)}<li><button class="nome" onclick={() => onclinica(k.id)}>{k.nome}</button><small>{k.usado_em ? `Assinou em ${diaCurto(partes(k.usado_em, FUSO).dia)}` : 'Digitou, ainda não pagou'}</small></li>{/each}</ul></section>{/if}
      {#if manda}
        {@render prazo()}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <div class="linha quebra">
          {#if mexeu}<button class="bt tinta" disabled={indo} onclick={() => muda(c.estado === 'parado', 'Cupom guardado.')}>Guardar</button>{/if}
          {#if c.estado === 'parado'}<button class="bt" disabled={indo} onclick={() => muda(false, `${c.codigo} volta a valer.`)}>Voltar a aceitar</button>
          {:else}<button class="bt critico" disabled={indo} onclick={() => muda(true, `${c.codigo} parou. Quem já assinou continua com o desconto.`)}>Parar de aceitar</button>{/if}
        </div>
        <p class="apoio">Quem já assinou continua com o desconto até o fim dos meses.</p>
      {/if}
    </div>
  {/if}
</Pop>

<style>
  .dois {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    align-items: start;
  }
  .juntos {
    display: flex;
    gap: 8px;
  }
  .juntos .entrada {
    min-width: 0;
    flex: 1;
  }
  .codigo {
    font-weight: 600;
    letter-spacing: 0.04em;
  }
  .link {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--bandeja);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  dl div,
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 40px;
    border-top: 1px solid var(--linha);
  }
  dd {
    margin: 0;
    text-align: right;
  }
  s,
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd b {
    margin-left: 6px;
    font-weight: 600;
  }
  h3 {
    margin-bottom: 6px;
    font-size: 14px;
    font-weight: 600;
  }
  .nome {
    min-height: var(--alvo);
    text-align: left;
    font-weight: 500;
  }
  @media (max-width: 480px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
