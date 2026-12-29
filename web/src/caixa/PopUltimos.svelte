<script lang="ts">
  import { quandoFoi } from '../ligacoes/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import { semAcento as sem } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { seFor, type Caiu, type ContaPossivel, type PixUltimo } from '../pix/chave';

  /** O que caiu na conta da clínica, lido do banco na hora. Quem pagou direto pela chave chega sem dono: aqui se diz de qual conta é. */
  const { de, onfecha, onmudou }: { de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  type Lista = { itens: PixUltimo[]; abertas: ContaPossivel[]; parou: string | null; /** Este banco só responde pelo código que ele criou. */ nao_conta?: boolean };
  let dias = $state<'1' | '7'>('1');
  let v = $state.raw<Lista | null>(null);
  let erro = $state('');
  /** Sem banco ligado, tentar de novo não muda nada: o que falta é ligar. */
  let desligado = $state(false);
  let indo = $state(false);
  let procura = $state<string | null>(null);
  let texto = $state('');
  const edita = sessao.pode('EditarFinanceiro');
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  let vez = 0;
  function busca(): void {
    const n = ++vez;
    void le<Lista>(`/pix/ultimos?dias=${dias}`).then(
      (x) => n === vez && ([v, erro] = [x, '']),
      (e: unknown) => n === vez && (ehErro(e, 'banco_desligado') ? (desligado = true) : (erro = recado(e))),
    );
  }
  busca();
  const achadas = $derived(texto.trim().length < 2 ? [] : (v?.abertas ?? []).filter((c) => sem(`${c.paciente?.nome ?? ''} ${c.descricao}`).includes(sem(texto.trim()))).slice(0, 5));
  async function eDesta(p: PixUltimo, c: ContaPossivel): Promise<void> {
    if (indo) return;
    indo = true;
    try {
      const r = await pede<Caiu>('POST', '/pix/ultimos', { numero: p.numero, lancamento_id: c.id, versao: c.versao }, { repete: true });
      avisos.mostra(`${reais(p.valor)} de ${c.paciente?.nome ?? c.descricao} no caixa.${r.falta ? ` Faltam ${reais(r.falta.valor)}.` : r.credito ? ` ${reais(r.credito)} de crédito.` : ''}`);
      procura = null;
      onmudou();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
    busca();
  }
</script>

{#snippet conta(p: PixUltimo, c: ContaPossivel)}
  {const serve = $derived(!c.inteira || c.valor === p.valor)}
  <li class="conta"><span class="cresce"><b>{c.paciente?.nome ?? c.descricao}</b><small>{c.descricao}, {reais(c.valor)}: {serve ? seFor(p.valor, c.valor, reais) : 'só fecha com o valor inteiro'}</small></span>{#if serve}<button class="bt" disabled={indo} aria-label="É desta conta: {c.paciente?.nome ?? ''}, {c.descricao}, {reais(c.valor)}" onclick={() => eDesta(p, c)}>É desta</button>{/if}</li>
{/snippet}

<Pop titulo="Últimos Pix que caíram" sub={desligado ? '' : v?.nao_conta ? 'Pagos pelo código feito aqui' : 'Lidos do seu banco agora'} tipo="gaveta" {de} largura={460} {onfecha}>
  {#snippet children(fecha)}
    {#if desligado}
      <div class="pilha"><p class="apoio">O banco da clínica ainda não está ligado. Com ele ligado, o Pix que cai aparece aqui.</p>
      {#if sessao.pode('ConfigurarModulos')}<div class="linha"><button class="bt" data-foco onclick={() => { fecha(); rota.vai('/clinica'); }}>Ligar o banco</button></div>{:else}<p class="miudo">Quem liga é a gerência, em Dados da clínica.</p>{/if}</div>
    {:else}
    <Segmento nome="Desde quando" opcoes={[{ v: '1', t: 'Hoje' }, { v: '7', t: '7 dias' }]} valor={dias} onmuda={(x) => { dias = x; v = null; busca(); }} />
    {#if erro || v?.parou}<p class="erro" role="alert">{erro || v?.parou}</p><button class="bt" onclick={busca}>Tentar de novo</button>
    {:else if !v}<Osso n={4} />
    {:else if !v.itens.length}<p class="apoio vazio">Nenhum Pix {dias === '1' ? 'caiu hoje' : 'caiu nos últimos 7 dias'}.</p>
    {:else}
      <ul class="lista">{#each v.itens as p (p.numero)}
        <li class="pix sobe">
          <p class="alto"><b class="cresce">{reais(p.valor)}</b><small>{alta(quando(p.quando))}</small></p>
          {#if p.nome || p.recado}<p class="de">{[p.nome, p.recado && `“${p.recado}”`].filter(Boolean).join(', ')}</p>{/if}
          {#if p.conta?.conferir}<p class="miudo">Não bateu com {p.conta.descricao}{p.conta.paciente ? `, de ${p.conta.paciente.nome}` : ''}. Está na lista para conferir.</p>
          {:else if p.conta?.desfeita}<p class="miudo">A conta foi desfeita: {p.conta.descricao}{p.conta.paciente ? `, de ${p.conta.paciente.nome}` : ''}. O dinheiro continua no banco.</p>
          {:else if p.conta}<p class="miudo">No caixa: {p.conta.descricao}{p.conta.paciente ? `, de ${p.conta.paciente.nome}` : ''}.</p>
          {:else if p.devolvido}<p class="miudo">Devolvido a quem pagou.</p>
          {:else if p.ja_no_caixa}<p class="miudo">Parece o que já está no caixa: {p.ja_no_caixa.descricao}{p.ja_no_caixa.paciente ? `, de ${p.ja_no_caixa.paciente.nome}` : ''}.</p>
          {:else if edita}
            <ul>{#each p.sugere as c (c.id)}{@render conta(p, c)}{/each}</ul>
            {#if procura === p.numero}
              <Acha nome="De quem é este Pix" dica="Nome da pessoa ou da conta" bind:valor={texto} />
              <ul>{#each achadas as c (c.id)}{@render conta(p, c)}{/each}</ul>
              {#if texto.trim().length > 1 && !achadas.length}<p class="miudo">Nenhuma conta aberta com esse nome. Receba pelo horário da pessoa, ou lance no caixa.</p>{/if}
            {:else}<button class="bt solto" onclick={() => { procura = p.numero; texto = ''; }}>{p.sugere.length ? 'É de outra conta' : 'Dizer de quem é'}</button>{/if}
          {:else}<p class="miudo">Ainda sem conta.</p>{/if}
        </li>
      {/each}</ul>
    {/if}
    {#if v?.nao_conta}<p class="apoio vazio">O seu banco só conta o Pix pago pelo código feito aqui. O que veio direto pela chave se vê no aplicativo dele.</p>{/if}
    {/if}
  {/snippet}
</Pop>

<style>
  .lista {
    margin-top: 14px;
  }
  .pix {
    display: grid;
    gap: 6px;
    padding: 13px 0;
    border-top: 1px solid var(--linha);
  }
  .alto {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  .alto b {
    font-size: 17px;
    font-variant-numeric: tabular-nums;
  }
  b {
    font-weight: 600;
  }
  .de {
    overflow-wrap: anywhere;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .conta {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 8px 8px 12px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .conta + .conta {
    margin-top: 6px;
  }
  .conta small {
    display: block;
  }
  .pix > .bt {
    justify-self: start;
    margin-left: -10px;
  }
  .vazio {
    margin-top: 18px;
  }
</style>
