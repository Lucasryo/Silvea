<script lang="ts">
  import { onMount } from 'svelte';
  import Topo from '../config/Topo.svelte';
  import { cnpjBonito, cnpjVale } from '../config/cnpj';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { copia } from '../nucleo/guarda';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import Logo from '../pecas/Logo.svelte';

  /** O que a lei pede no papel: quem atende, onde e com que registro. A folha ao lado muda enquanto se escreve. */
  interface Dados { nome: string; subtitulo: string | null; endereco: string | null; cnpj: string | null; cnes: string | null; telefone: string | null; versao: number }
  let era = $state.raw<Dados | null>(null);
  let m = $state<Dados | null>(null);
  let erro = $state('');
  let ruim = $state('');
  let indo = $state(false);
  const guarda = copia<Dados>('clinica', () => era?.versao ?? 0);
  const t = (v: string | null): string | null => v?.trim() || null;
  const so = (x: Dados): Omit<Dados, 'versao'> => ({ nome: x.nome.trim(), subtitulo: t(x.subtitulo), endereco: t(x.endereco), cnpj: t(x.cnpj), cnes: t(x.cnes), telefone: t(x.telefone) });
  const mudou = $derived(Boolean(era && m && JSON.stringify(so(era)) !== JSON.stringify(so(m))));
  const cnpjRuim = $derived(Boolean(m?.cnpj?.trim() && !cnpjVale(m.cnpj)));
  const falta = $derived(m ? [!t(m.endereco) && 'o endereço', !t(m.telefone) && 'o telefone', !t(m.cnpj) && 'o CNPJ'].filter(Boolean) : []);
  function poe(x: Dados): void {
    era = { ...x, cnpj: x.cnpj && cnpjBonito(x.cnpj) };
    m = { ...era };
  }
  async function carrega(): Promise<void> {
    try {
      poe(await le<Dados>('/clinica/dados'));
      const v = guarda.antiga();
      if (v?.versao === era!.versao) m = v.v;
      else guarda.tira();
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void carrega());
  $effect(() => {
    if (mudou) guarda.poe($state.snapshot(m)!);
    else if (era) guarda.tira();
  });
  async function manda(x: Omit<Dados, 'versao'>, versao: number): Promise<Dados> {
    const n = await pede<Dados>('PUT', '/clinica/dados', { ...x, versao });
    sessao.veste({ ...sessao.clinica!, nome: n.nome });
    guarda.tira();
    poe(n);
    return n;
  }
  async function salva(): Promise<void> {
    indo = true;
    ruim = '';
    const antes = so(era!);
    try {
      const n = await manda(so(m!), era!.versao);
      avisos.mostra('Dados salvos. Os próximos papéis já saem assim.', () => void manda(antes, n.versao).then(() => avisos.mostra('Voltaram os dados de antes.'), (e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      ruim = recado(e);
      if (ehErro(e, 'versao_antiga')) {
        const meu = $state.snapshot(m)!;
        await carrega();
        m = { ...meu, versao: era!.versao };
        ruim = 'Outra pessoa salvou agora. O que você escreveu continua aqui: confira e salve de novo.';
      }
    }
    indo = false;
  }
</script>

<div class="pagina">
  <Topo titulo="Dados da clínica" sub="Saem no alto e no pé de todo documento." />
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={carrega}>Tentar de novo</button></p>{/if}
  {#if m}
    <div class="duas">
      <form onsubmit={(e) => { e.preventDefault(); void salva(); }}>
        <label class="campo"><span>Nome da clínica</span><input class="entrada" required maxlength="80" bind:value={m.nome} /></label>
        <label class="campo"><span>Linha de baixo</span><input class="entrada" maxlength="80" placeholder="Clínica integrada" bind:value={m.subtitulo} /></label>
        <label class="campo"><span>Endereço completo</span><input class="entrada" maxlength="200" placeholder="Rua, número, bairro, cidade, estado" bind:value={m.endereco} /></label>
        <div class="par"><label class="campo"><span>Telefone</span><input class="entrada" inputmode="tel" maxlength="20" bind:value={m.telefone} /></label>
          <label class="campo"><span>CNES</span><input class="entrada" inputmode="numeric" maxlength="7" autocomplete="off" bind:value={m.cnes} /></label></div>
        <label class="campo"><span>CNPJ</span><input class="entrada" maxlength="18" autocomplete="off" aria-invalid={cnpjRuim} value={m.cnpj ?? ''} oninput={(e) => { m!.cnpj = cnpjBonito(e.currentTarget.value); e.currentTarget.value = m!.cnpj; }} />{#if cnpjRuim}<small class="erro">Confira: este número não fecha.</small>{/if}</label>
        {#if falta.length}<p class="aviso">Falta {falta.join(' e ')}. Receita e atestado precisam disso para valer sem dúvida.</p>{/if}
        {#if ruim}<p class="erro" role="alert">{ruim}</p>{/if}
        <div class="linha"><button class="bt tinta" disabled={!mudou || indo || cnpjRuim || !m.nome.trim()}>Salvar</button>{#if mudou}<button type="button" class="bt solto surge" onclick={() => { m = { ...era! }; ruim = ''; }}>Voltar como estava</button>{/if}</div>
      </form>
      <section class="bandeja" aria-label="Como sai no papel"><header>Como sai no papel</header>
        <div class="folha">
          <div class="alto"><Logo t={20} /><p><b>{m.nome || 'Nome da clínica'}</b>{#if t(m.subtitulo)}<br />{m.subtitulo}{/if}</p></div>
          <h3>Atestado</h3>
          <i></i><i></i><i style:width="62%"></i>
          <div class="assina"><span></span>Quem atende e o registro<br />{diaCheio(sessao.hoje)}</div>
          <footer>{[t(m.endereco), t(m.telefone)].filter(Boolean).join('  ·  ') || 'Endereço e telefone'}<br />{[t(m.cnpj) && `CNPJ ${m.cnpj}`, t(m.cnes) && `CNES ${m.cnes}`].filter(Boolean).join('  ·  ') || 'CNPJ e CNES'}</footer>
        </div>
      </section>
    </div>
  {/if}
</div>

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 420px) minmax(0, 460px);
    gap: 48px;
    align-items: start;
  }
  form {
    display: grid;
    gap: 16px;
  }
  .par {
    display: grid;
    grid-template-columns: 1fr 130px;
    gap: 12px;
  }
  .aviso {
    padding: 10px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .folha {
    display: grid;
    grid-template-rows: auto auto auto auto auto 1fr auto;
    gap: 11px;
    aspect-ratio: 0.72;
    padding: 34px 36px 26px;
    border-radius: 6px;
    background: #fff;
    box-shadow: var(--sombra);
    color: var(--tinta-2);
    font-size: 11.5px;
    line-height: 1.45;
  }
  .alto {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 20px;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--linha-forte);
    text-align: right;
  }
  b {
    color: var(--tinta);
    font-weight: 600;
  }
  h3 {
    margin: 14px 0 6px;
    font-size: 17px;
  }
  i {
    height: 7px;
    border-radius: 3px;
    background: var(--bandeja);
  }
  .assina {
    align-self: end;
    justify-self: center;
    text-align: center;
  }
  .assina span {
    display: block;
    width: 190px;
    margin-bottom: 6px;
    border-top: 1px solid var(--tinta-3);
  }
  footer {
    padding-top: 12px;
    border-top: 1px solid var(--linha);
    text-align: center;
    overflow-wrap: anywhere;
  }
  @media (max-width: 1000px) {
    .duas {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
  }
</style>
