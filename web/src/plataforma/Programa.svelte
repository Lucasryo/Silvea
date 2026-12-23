<script lang="ts">
  import { plural } from '../nucleo/texto';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import { ha, milhar, quando } from './console';
  import { espera, type Dev } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';

  /** O que está rodando: a versão, o que já entrou no banco e o que está na fila agora. */
  const f = new Fonte<Dev>(() => '/plataforma/dev');
  deTempos(() => void f.olha(), 10_000);
  let tudo = $state(false);
  const presas = $derived((f.v?.filas ?? []).filter((x) => x.mais_velha_s > 300));
  const migracoes = $derived([...(f.v?.migracoes ?? [])].sort((a, b) => b.n - a.n));
  /** O nome do arquivo não leva acento. Quem lê, lê com ele. */
  const ACENTO: Record<string, string> = { clinico: 'clínico', operacao: 'operação', relatorios: 'relatórios', anotacoes: 'anotações', municipios: 'municípios', ligacoes: 'ligações', orcamento: 'orçamento', juncao: 'junção', historico: 'histórico', areas: 'áreas', nutricao: 'nutrição', veterinaria: 'veterinária', replica: 'réplica', vigilancia: 'vigilância' };
  const nome = (t: string): string => t.split('_').map((x) => ACENTO[x] ?? x).join(' ').replace(/^./, (l) => l.toUpperCase());
</script>

<div class="pagina-p tudo">
  <Espera {f} n={7} />
  {#if f.v}{const v = $derived(f.v!)}
    <h2>Versão <code>{v.versao.slice(0, 10)}</code> no ar. <span>{presas.length ? `${plural(presas.length, 'fila está presa', 'filas estão presas')}.` : 'As filas estão andando.'}</span></h2>
    <section><h3>Filas</h3><table class="simples"><thead><tr><th>O que espera</th><th class="num">Na fila</th><th class="num">A mais antiga</th><th class="num">Com falha</th></tr></thead><tbody>{#each v.filas as x (x.nome)}<tr><td>{nome(x.nome)}</td><td class="num"><b>{x.esperando || 'Vazia'}</b></td><td class={['num', { mal: x.mais_velha_s > 300 }]}>{x.esperando ? `há ${espera(x.mais_velha_s)}` : ''}</td><td class={['num', { atencao: x.falhas }]}>{x.falhas || ''}</td></tr>{/each}</tbody></table></section>
    <div class="dois">
      <section><h3>Banco agora</h3><p class="fala">{plural(v.banco.conexoes, 'conexão aberta', 'conexões abertas')}, {plural(v.banco.consultas, 'consulta rodando', 'consultas rodando')} e {v.banco.travas ? plural(v.banco.travas, 'esperando outra', 'esperando outras') : 'nenhuma esperando outra'}.</p><a class="bt" href="#sistema/maquina">Ver a máquina</a></section>
      <section><h3>API aberta, em 24 horas</h3><p class="fala">{v.api.chamadas_24h ? `${milhar(v.api.chamadas_24h)} ${v.api.chamadas_24h === 1 ? 'chamada' : 'chamadas'} de ${plural(v.api.chaves_ativas, 'chave', 'chaves')}, ${v.api.erradas ? `${milhar(v.api.erradas)} com erro` : 'nenhuma com erro'}` : 'Ninguém chamou'}. {v.avisos.certos ? plural(v.avisos.certos, 'aviso entregue', 'avisos entregues') : 'Nenhum aviso entregue'}{v.avisos.errados ? ` e ${v.avisos.errados} com falha` : ''}.</p><a class="bt" href="#api">Ver por caminho</a></section>
    </div>
    <section><h3>Migrações <span>{migracoes.length ? `a última é a ${migracoes[0]?.n}` : ''}</span></h3><ol>{#each tudo ? migracoes : migracoes.slice(0, 8) as m (m.n)}<li><code>{String(m.n).padStart(4, '0')}</code><span class="cresce">{nome(m.nome)}</span><time title={quando(m.em)}>{ha(m.em)}</time></li>{/each}</ol>{#if migracoes.length > 8}<button class="bt solto" onclick={() => (tudo = !tudo)}>{tudo ? 'Só as últimas' : `Ver as ${migracoes.length}`}</button>{/if}</section>
  {/if}
</div>

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 30px;
    max-width: 1000px;
  }
  h2 {
    font-size: clamp(20px, 2.2vw, 26px);
    font-weight: 600;
    letter-spacing: -0.028em;
  }
  h2 span,
  h3 span {
    color: var(--tinta-2);
    font-weight: 400;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  code {
    font-size: 0.92em;
  }
  .dois {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 30px 44px;
  }
  .fala {
    margin-bottom: 12px;
    line-height: 1.6;
  }
  .simples {
    width: 100%;
    border-spacing: 0;
  }
  th,
  td {
    height: 42px;
    padding: 0 14px 0 0;
    border-bottom: 1px solid var(--linha);
    text-align: left;
  }
  th {
    height: 34px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
  }
  .num {
    text-align: right;
  }
  td b {
    font-weight: 600;
  }
  .mal {
    color: var(--critico);
    font-weight: 600;
  }
  .atencao {
    color: var(--atencao);
    font-weight: 600;
  }
  li {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 38px;
    border-bottom: 1px solid var(--linha);
  }
  li code,
  time {
    color: var(--tinta-2);
  }
</style>
