<script lang="ts">
  import { ehErro, pede as manda, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { depoisDeDevolver, estado, pede, planoCom, resumeAssinantes, naoVoltou, semResposta, sobe, valorVelho, type Assinante, type Assinantes, type Faz, type Junto } from './assinaturas';
  import PopAssinatura from './PopAssinatura.svelte';
  import { daCobranca } from './explica';
  import { posso } from './posso.svelte';

  /** Quem paga sozinho todo mês. O que espera uma decisão vem primeiro, na ordem que o servidor manda. */
  const { busca, onclinica }: { busca: string; onclinica: (id: Id) => void } = $props();
  const f = new Fonte<Assinantes>(() => '/plataforma/assinaturas');
  let pop = $state.raw<{ id: Id; de: Origem; quer?: 'leitura' } | null>(null);
  deTempos(() => void (pop || f.olha()), 60_000);
  let so = $state(false);
  const itens = $derived(f.v?.itens ?? []);
  const esperam = $derived(itens.filter(pede));
  /** O motivo que mais se repete: quase sempre é um só, o da nossa chave, e não um por clínica. */
  const mudas = $derived(itens.filter(semResposta));
  const motivo = $derived(mudas.length ? daCobranca(mudas[0]!.falhou_porque) : null);
  const vistos = $derived((so && esperam.length ? esperam : itens).filter((a) => semAcento(`${a.nome} ${a.plano}`).includes(semAcento(busca.trim()))));
  const aberta = $derived(itens.find((a) => a.clinica === pop?.id));
  const DISSE: Record<Exclude<Faz, 'conferir' | 'devolve'>, string> = { leitura: 'fica só para leitura nesta madrugada, se não pagar antes', desiste: 'continua funcionando', valor: 'passa a pagar o valor do contrato na próxima cobrança', cancela: 'não é mais cobrada', mantem: 'continua com o preço de agora', visto: 'continua como está' };
  /** Devolve o que deu errado, para a janela dizer ali mesmo. */
  async function faz(a: Assinante, q: Faz, junto: Junto = {}): Promise<string> {
    try {
      const n = await manda<Assinante>('POST', `/plataforma/clinicas/${a.clinica}/assinatura`, { versao: a.versao, faz: q, ...junto }, { repete: false });
      f.v = { ...f.v!, itens: f.v!.itens.map((x) => (x.clinica === n.clinica ? n : x)) };
      if (q === 'conferir') avisos.mostra(n.falhas ? `${a.nome}. ${daCobranca(n.falhou_porque).t}.` : `${a.nome}: conferida agora.`);
      else if (q === 'valor' && n.aumento) avisos.mostra(`${a.nome} ${n.aumento.avisados ? 'foi avisada, e' : 'ainda não foi avisada, e'} o preço sobe em ${diaCurto(n.aumento.em)}.`);
      else if (q === 'devolve') {
        const d = depoisDeDevolver(n);
        avisos[d.ruim ? 'ruim' : 'mostra'](`${a.nome} ${d.t}.`);
      } else avisos.mostra(`${a.nome} ${DISSE[q]}.`, q === 'leitura' ? () => void faz(n, 'desiste').then((e) => e && avisos.ruim(e)) : undefined);
      return '';
    } catch (e) {
      if (ehErro(e, 'versao_antiga', 'cedo_demais', 'nada_marcado', 'sem_assinatura', 'cobranca_desligada', 'ja_avisado', 'nada_a_devolver')) void f.olha();
      return recado(e);
    }
  }
</script>

<Espera {f} n={8} />
{#if f.v}
  {#if !f.v.ligada}<p class="parada">A cobrança está desligada: nada novo se assina.{#if posso('equipe')}{' '}<a href="#provedores">Ligar em Stripe e e-mail</a>{:else}{' '}Quem liga é o dono.{/if}</p>{/if}
  {#if motivo}<div class="parada mal" role="status"><p><b>{motivo.t}.</b> {motivo.efeito}</p><p>{motivo.faz}</p>{#if motivo.ir && motivo.ir.h !== 'assinaturas'}<a class="bt" href="#{motivo.ir.h}">{motivo.ir.t}</a>{/if}</div>{/if}
  {#if itens.length}
    <p class="frase">{resumeAssinantes(itens)} <span>O Stripe cobra sozinho. Deixar só para leitura é sempre escolha de uma pessoa.</span></p>
    {#if esperam.length && esperam.length < itens.length}<div class="linha quebra filtros"><button class="pilula" aria-pressed={!so} onclick={() => (so = false)}>Todas, {itens.length}</button><button class="pilula" aria-pressed={so} onclick={() => (so = true)}>Pedem uma decisão, {esperam.length}</button></div>{/if}
    {#if vistos.length}<Tabela nome="Assinaturas" vez={String(so)}>
      {#snippet alto()}<th>Clínica</th><th>Próxima cobrança</th><th>Como está</th><th class="num">Por mês</th><th><span class="so-leitor">Ação</span></th>{/snippet}
      {#snippet linhas()}{#each vistos as a (a.clinica)}{const e = $derived(estado(a))}
        <tr class="toca" data-id={a.clinica} onclick={naLinha((ev) => (pop = { id: a.clinica, de: origemDe(ev) }))}>
          <td class="um"><Quem nome={a.nome} sub={planoCom(a)} onabre={(ev) => (pop = { id: a.clinica, de: origemDe(ev) })} /></td>
          <td class="larga">{a.cobra_em && !a.cancela_em ? diaCurto(a.cobra_em) : ''}</td>
          <td class="tres"><span class={['etiqueta', e.tom]}>{e.t}</span>{#if a.olhar}<small>{a.olhar === 'encerrada' ? 'Pagou depois de encerrada' : a.olhar === 'parte' ? 'Voltou uma parte' : 'Devolvida, e segue cobrando'}</small>{:else if naoVoltou(a)}<small>A devolução não passou</small>{:else if semResposta(a)}<small>{daCobranca(a.falhou_porque).t}</small>{/if}</td>
          <td class="num dois">{reais(a.valor)}{#if valorVelho(a)}<small>no contrato, {reais(a.valor_contrato)}</small>{:else if a.aumento}<small class="quieta">{reais(a.aumento.para)} a partir de {diaCurto(a.aumento.em)}</small>{:else if a.troca}<small class="quieta">a partir de {diaCurto(a.troca.em)}</small>{:else if a.volta_em && a.volta_para}<small>até {diaCurto(a.volta_em)}, depois {reais(a.volta_para)}</small>{/if}</td>
          <td class="acao">{#if posso('cobranca') && pede(a)}<button class="bt" onclick={(ev) => (pop = { id: a.clinica, de: origemDe(ev) })}>{a.pode_leitura && !a.leitura_em && !a.so_leitura || a.olhar || naoVoltou(a) ? 'Decidir' : valorVelho(a) ? (sobe(a) ? 'Avisar do preço' : 'Acertar o valor') : 'Ver o que houve'}</button>{/if}</td>
        </tr>{/each}{/snippet}
    </Tabela>
    {:else}<Vazio titulo={`Nenhuma clínica com "${busca.trim()}"`} />{/if}
  {:else}<Vazio titulo="Ninguém assina ainda" texto="Quando uma clínica assinar em Meu plano, ela aparece aqui, com o próximo pagamento." />{/if}
{/if}
{#if pop && aberta}<PopAssinatura a={aberta} dias={f.v!.dias_para_leitura} de={pop.de} onfecha={() => (pop = null)} onfaz={(q, junto) => faz(aberta!, q, junto)} {onclinica} />{/if}

<style>
  .frase {
    margin-bottom: 14px;
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  .frase span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  .parada {
    margin-bottom: 14px;
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .mal {
    display: grid;
    justify-items: start;
    gap: 8px;
    background: var(--atencao-suave);
  }
  .mal b {
    font-weight: 600;
  }
  .filtros {
    margin-bottom: 12px;
  }
  small {
    display: block;
    color: var(--atencao);
    font-size: 12.5px;
  }
  .quieta {
    color: var(--tinta-2);
    white-space: nowrap;
  }
</style>
