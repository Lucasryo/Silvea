<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import Chave from '../modulos/Chave.svelte';
  import { leReais, noCampo, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import Area from './Area.svelte';
  import Campo from './Campo.svelte';
  import type { Catalogo } from './catalogo.svelte';
  import { areasDaCasa, CORES, type Tipo } from './catalogo';
  import { guardaDias, guardaDuracao, guardaNome, guardaPreco } from './guarda';
  import Previa from './Previa.svelte';

  /** Um tipo de atendimento por dentro. Ao lado da tabela mostra o que não cabe nela; na gaveta do celular, tudo. */
  interface Props { c: Catalogo; t: Tipo; tudo?: boolean; onsaiu?: () => void }
  const { c, t, tudo = false, onsaiu }: Props = $props();
  const lista = $derived(c.em('tipos'));
  const n = $derived(lista.findIndex((x) => x.id === t.id));
  const cores = $derived(t.cor && !CORES.some((x) => x.v.toLowerCase() === t.cor!.toLowerCase()) ? [...CORES, { v: t.cor, t: 'A de agora' }] : CORES);
  const areas = $derived(areasDaCasa(agenda.profissionais, [...lista, ...c.fora('tipos')]));
  let preparo = $derived(t.preparo ?? '');
  /** O preço e o tempo que fogem do tipo ficam com a pessoa: abre só quem precisa. */
  let foge = $state<Id | ''>('');
  const faz = (id: Id): Tipo['profissionais'][number] | undefined => t.profissionais.find((p) => p.id === id);
  const troca = (id: Id, m: Partial<Tipo['profissionais'][number]>): Tipo['profissionais'] => t.profissionais.map((p) => (p.id === id ? { ...p, ...m } : p));
  function vira(id: Id, curto: string): void {
    const tinha = faz(id);
    void c.muda('tipos', t, { profissionais: tinha ? t.profissionais.filter((p) => p.id !== id) : [...t.profissionais, { id, duracao_min: null, preco: null }] }, tinha ? `${curto} não faz mais ${t.nome}.` : `${curto} faz ${t.nome}.`);
  }
  function guardaPreparo(): void {
    const v = preparo.trim() || null;
    if (v !== t.preparo) void c.muda('tipos', t, { preparo: v }, v ? `Preparo de ${t.nome} guardado.` : `${t.nome} ficou sem preparo.`);
  }
</script>

<div class="tipo">
  <Previa {t} />
  {#if tudo}
    <div class="campos">
      <div class="ficha"><span>Nome</span><Campo valor={t.nome} nome="Nome" onmuda={(x) => guardaNome(c, t, x)} /></div>
      <div class="ficha"><span>Duração</span><Campo valor={duracao(t.duracao_min)} nome="Duração" max={12} onmuda={(x) => guardaDuracao(c, t, x)} /></div>
      <div class="ficha"><span>Preço</span><Campo valor={noCampo(t.preco)} nome="Preço em reais" modo="decimal" dica="Sem preço" vazio max={14} onmuda={(x) => guardaPreco(c, t, x)} /></div>
      <div class="ficha"><span>Volta em</span><Campo valor={t.retorno_dias ? `${t.retorno_dias} dias` : ''} nome="Volta em quantos dias" modo="numeric" dica="Não volta" vazio max={8} onmuda={(x) => guardaDias(c, t, x)} /></div>
      {#if sessao.tem('agendamento_online')}<div class="ficha"><span>Marcar pela internet</span><span class="cresce"></span><Chave nome="Marcar {t.nome} pela internet" on={t.online} onmuda={() => c.muda('tipos', t, { online: !t.online }, t.online ? `${t.nome} sai da internet.` : `${t.nome} pode ser marcado pela internet.`)} /></div>{/if}
    </div>
  {/if}
  <fieldset>
    <legend class="rotulo">Cor na agenda</legend>
    <div class="cores" role="radiogroup" aria-label="Cor na agenda">
      {#each cores as x (x.v)}{const eh = $derived(t.cor?.toLowerCase() === x.v.toLowerCase())}<button type="button" role="radio" aria-checked={eh} aria-label={x.t} title={x.t} style:--t={x.v} onclick={() => { if (!eh) void c.muda('tipos', t, { cor: x.v }, `${t.nome}: ${x.t.toLowerCase()}.`); }}><i>{#if eh}<Icone nome="certo" />{/if}</i></button>{/each}
      <button type="button" role="radio" class="nenhuma" aria-checked={!t.cor} aria-label="Sem cor" title="Sem cor" onclick={() => { if (t.cor) void c.muda('tipos', t, { cor: null }, `${t.nome} ficou sem cor.`); }}><i></i></button>
    </div>
  </fieldset>
  <div class="ficha video"><span class="cresce">Por vídeo<small>Quem abre o link lê que não precisa ir até a clínica</small></span><Chave nome="{t.nome} por vídeo" on={t.por_video} onmuda={() => c.muda('tipos', t, { por_video: !t.por_video }, t.por_video ? `${t.nome} volta a ser na clínica.` : `${t.nome} é por vídeo.`)} /></div>
  <label class="campo"><span>Preparo</span><textarea data-guardado class="entrada" rows="2" maxlength="1000" placeholder="O que a pessoa precisa saber antes de vir" value={preparo} oninput={(e) => (preparo = e.currentTarget.value)} onblur={guardaPreparo}></textarea></label>
  {#if areas.length > 1 || t.especialidade}<Area {areas} valor={t.especialidade ?? ''} onmuda={(x) => c.muda('tipos', t, { especialidade: x || null }, x ? `${t.nome}: ${x}.` : `${t.nome} ficou sem especialidade.`)} />{/if}
  {#if agenda.profissionais.length}
    <fieldset>
      <legend class="rotulo">Quem faz</legend>
      <ul>
        {#each agenda.profissionais as p (p.id)}{const f = $derived(faz(p.id))}
          <li class={{ faz: f }}>
            <div class="quem"><label><input type="checkbox" checked={Boolean(f)} onchange={() => vira(p.id, p.curto)} /><span class="cresce">{p.curto}</span></label>
              {#if f}<button type="button" class="bt solto" aria-expanded={foge === p.id} aria-label="Tempo e preço de {p.curto}" onclick={() => (foge = foge === p.id ? '' : p.id)}>{f.duracao_min || f.preco !== null ? [f.duracao_min && duracao(f.duracao_min), f.preco !== null && reais(f.preco)].filter(Boolean).join(', ') : 'Igual ao tipo'}<Icone nome="baixo" /></button>{/if}</div>
            {#if f && foge === p.id}
              <div class="dele surge"><div class="ficha"><span>Duração</span><Campo valor={f.duracao_min ? duracao(f.duracao_min) : ''} nome="Duração com {p.curto}" dica={duracao(t.duracao_min)} vazio max={12} onmuda={(x) => guardaDuracao(c, t, x, (duracao_min) => ({ profissionais: troca(p.id, { duracao_min }) }), p.curto)} /></div>
                <div class="ficha"><span>Preço</span><Campo valor={noCampo(f.preco)} nome="Preço com {p.curto}" modo="decimal" dica={t.preco === null ? 'Sem preço' : noCampo(t.preco)} vazio max={14} onmuda={(x) => { const preco = x ? leReais(x) : null; if (x && preco === null) return 'Escreva só o valor, como 400 ou 80,50.'; void c.muda('tipos', t, { profissionais: troca(p.id, { preco }) }, preco === null ? `${p.curto} cobra o preço do tipo.` : `${t.nome} com ${p.curto}: ${reais(preco)}.`); }} /></div></div>
            {/if}
          </li>
        {/each}
      </ul>
      {#if !t.profissionais.length}<p class="falta">Ninguém faz ainda. Assim não aparece na hora de marcar.</p>{/if}
    </fieldset>
  {/if}
  {#if tudo}
    <div class="pe">
      <button class="bt so" aria-label="Subir na lista" disabled={n < 1} onclick={() => c.move('tipos', t.id, n - 1)}><Icone nome="cima" /></button>
      <button class="bt so" aria-label="Descer na lista" disabled={n >= lista.length - 1} onclick={() => c.move('tipos', t.id, n + 1)}><Icone nome="baixo" /></button>
      <span class="miudo cresce">{n + 1}º de {lista.length}</span>
      <button class="bt" disabled={lista.length < 2} onclick={() => { onsaiu?.(); void c.muda('tipos', t, { ativo: false }, `${t.nome} saiu de uso. O que já está marcado continua.`); }}>Tirar de uso</button>
    </div>
  {/if}
</div>

<style>
  .tipo {
    display: grid;
    gap: 16px;
  }
  .campos {
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  .ficha {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 2px 5px 2px 12px;
  }
  .ficha + .ficha {
    border-top: 1px solid var(--linha);
  }
  .ficha > span:first-child {
    flex: 0 0 84px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ficha:has(.cresce) > span:first-child {
    flex: none;
  }
  .ficha.video > span:first-child {
    flex: 1;
    color: var(--tinta);
  }
  .video small {
    display: block;
    color: var(--tinta-3);
  }
  .ficha > :global(.campo-vivo) {
    flex: 1;
  }
  .cores {
    display: flex;
    flex-wrap: wrap;
    margin: 6px 0 0 -7px;
  }
  .cores button {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    border-radius: var(--r-p);
  }
  .cores i {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: var(--t);
    color: #fff;
    transition: transform 160ms var(--curva);
  }
  .cores button:hover i {
    transform: scale(1.12);
  }
  .cores [aria-checked='true'] i,
  .cores .nenhuma[aria-checked='true'] i {
    box-shadow: 0 0 0 2px var(--papel), 0 0 0 4px var(--t);
  }
  .cores .nenhuma i {
    --t: var(--tinta-3);
    background: linear-gradient(to top right, transparent calc(50% - 1px), var(--tinta-3) calc(50% - 1px) calc(50% + 1px), transparent calc(50% + 1px));
    box-shadow: inset 0 0 0 1px var(--linha-forte);
  }
  textarea {
    min-height: 62px;
    resize: vertical;
    field-sizing: content;
  }
  ul {
    margin-top: 6px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .quem {
    display: flex;
    align-items: center;
    min-height: max(42px, var(--alvo));
    padding-right: 4px;
  }
  label:has([type='checkbox']) {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 10px;
    min-height: max(42px, var(--alvo));
    padding-left: 12px;
    cursor: pointer;
  }
  [type='checkbox'] {
    width: 17px;
    height: 17px;
    margin: 0;
    accent-color: var(--cor);
  }
  .quem .bt {
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 450;
  }
  .dele {
    border-top: 1px solid var(--linha);
    background: var(--nevoa);
  }
  .falta {
    margin-top: 8px;
    color: var(--atencao);
    font-size: 13px;
  }
  .pe {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 4px;
  }
</style>
