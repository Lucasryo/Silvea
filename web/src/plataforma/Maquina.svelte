<script lang="ts">
  import { plural } from '../nucleo/texto';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { ha, milhar } from './console';
  import { peso, tempoDe, type SaudeInteira } from './sistema';

  /** O que roda sozinho e o banco por dentro. Nada aqui tem valor de ninguém: a consulta aparece só com o desenho dela. */
  const { s }: { s: SaudeInteira } = $props();
  const cada = (n: number): string => (n < 60 ? `${n} s` : n < 3600 ? `${Math.round(n / 60)} min` : `${Math.round(n / 3600)} h`);
  const b = $derived(s.banco);
</script>

<div class="tudo">
  <section><h3>O que roda sozinho</h3>{#if s.tarefas.length}
    <Tabela nome="Tarefas de fundo">{#snippet alto()}<th>Tarefa</th><th>Como está</th><th>Última vez</th><th class="larga">De quanto em quanto</th><th class="num larga">Levou</th><th class="num larga">Falhou</th><th class="larga">Servidor</th>{/snippet}
      {#snippet linhas()}{#each s.tarefas as t (t.nome + t.servidor)}<tr><td class="um">{t.nome}</td><td class="dois"><span class={['etiqueta', t.parada ? 'critico' : t.certo ? 'feito' : 'atencao']}>{t.parada ? 'Parada' : t.certo ? 'Certa' : 'Falhou'}</span></td><td class="tres">{ha(t.ultima)}</td><td class="larga">{cada(t.cada_s)}</td><td class="num larga">{tempoDe(t.ms)}</td><td class="num larga">{t.falhas ? plural(t.falhas, 'vez', 'vezes') : ''}</td><td class="larga">{t.servidor}</td></tr>{/each}{/snippet}</Tabela>
    {:else}<p class="apoio">Aparece um minuto depois de o servidor subir.</p>{/if}</section>
  <section><h3>Banco agora</h3><dl>
    <div><dt>Leituras que já estavam na memória</dt><dd class={{ ruim: b.acertos !== null && b.acertos < 95 }}>{b.acertos === null ? 'Sem conta ainda' : `${b.acertos.toLocaleString('pt-BR')}%`}</dd></div>
    <div><dt>Esperando outra terminar</dt><dd class={{ ruim: b.esperando > 5 }}>{b.esperando || 'Nenhuma'}</dd></div>
    <div><dt>A mais demorada em curso</dt><dd class={{ ruim: b.mais_longa_s > 60 }}>{b.mais_longa_s ? plural(b.mais_longa_s, 'segundo', 'segundos') : 'Nenhuma'}</dd></div>
    <div><dt>Travas entre duas gravações</dt><dd class={{ ruim: b.travas > 0 }}>{b.travas ? milhar(b.travas) : 'Nenhuma'}</dd></div>
  </dl></section>
  <section><h3>As maiores tabelas</h3>
    <Tabela nome="Tabelas do banco">{#snippet alto()}<th>Tabela</th><th class="num">Tamanho</th><th class="num larga">Só de índice</th><th class="num larga">Linhas</th><th class="num larga">Para limpar</th><th>Última limpeza</th>{/snippet}
      {#snippet linhas()}{#each s.tabelas as t (t.nome)}<tr><td class="um">{t.nome}</td><td class="num dois">{peso(t.bytes)}</td><td class="num larga">{peso(t.indices)}</td><td class="num larga">{milhar(t.linhas)}</td><td class={['num larga', { ruim: t.mortas > 10_000 && t.mortas > t.linhas * 0.4 }]}>{t.mortas ? milhar(t.mortas) : ''}</td><td class="tres apagado">{t.limpa_em ? ha(t.limpa_em) : 'Ainda não precisou'}</td></tr>{/each}{/snippet}</Tabela></section>
  <section><h3>As consultas que mais gastam</h3>{#if s.consultas?.length}
    <Tabela nome="Consultas mais pesadas">{#snippet alto()}<th>Consulta</th><th class="num">Tempo somado</th><th class="num larga">Vezes</th><th class="num larga">Média</th><th class="num larga">Linhas</th>{/snippet}
      {#snippet linhas()}{#each s.consultas as c, i (i)}<tr><td class="um"><details><summary>{c.texto.slice(0, 90)}</summary><p>{c.texto}</p></details></td><td class="num dois">{tempoDe(c.total_ms)}</td><td class="num larga">{milhar(c.vezes)}</td><td class="num larga">{tempoDe(c.media_ms)}</td><td class="num larga">{milhar(c.linhas)}</td></tr>{/each}{/snippet}</Tabela>
    {:else}<p class="apoio">{s.consultas ? 'Nenhuma consulta contada ainda.' : 'Este banco não conta as consultas. Na instalação de produção a contagem já vem ligada.'}</p>{/if}</section>
</div>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 28px;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 16px 24px;
    margin: 0;
  }
  dt {
    color: var(--tinta-2);
    font-size: 13px;
  }
  dd {
    margin: 2px 0 0;
    font-size: 17px;
    font-weight: 600;
  }
  .ruim {
    color: var(--critico);
    font-weight: 600;
  }
  summary {
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  details {
    max-width: 52ch;
  }
  details p {
    padding-top: 6px;
    overflow-wrap: anywhere;
    white-space: normal;
  }
</style>
