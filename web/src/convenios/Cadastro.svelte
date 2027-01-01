<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import Aconteceu from '../pecas/novas/Aconteceu.svelte';
  import PorGuardar from './PorGuardar.svelte';
  import { corpoFicha } from './regra';
  import type { Ficha } from './tipos';

  /** Quem é o convênio: o nome que sai em tudo, os apelidos que a equipe escreve e com quem falar. */
  interface Props { f: Ficha; onmudou: (f: Ficha) => void; onvelha: () => void; sujo: boolean }
  let { f, onmudou, onvelha, sujo = $bindable() }: Props = $props();
  const pode = $derived(sessao.pode('ConfigurarFaturamento'));
  // svelte-ignore state_referenced_locally
  let v = $state({ nome: f.nome, contato: f.contato ?? '', contrato: f.contrato_em ?? '', nota: f.observacao ?? '', ans: f.registro_ans ?? '', codigo: f.codigo_na_operadora ?? '', consulta: f.tipo_consulta ?? '' });
  // svelte-ignore state_referenced_locally
  let tambem = $state([...f.tambem]);
  let outro = $state('');
  let erro = $state('');
  let indo = $state(false);
  const mudaNome = $derived(v.nome.trim() !== f.nome);
  const mudaResto = $derived((v.contato.trim() || null) !== f.contato || (v.contrato || null) !== f.contrato_em || (v.nota.trim() || null) !== f.observacao || (v.ans.trim() || null) !== f.registro_ans || (v.codigo.trim() || null) !== f.codigo_na_operadora || (v.consulta || null) !== f.tipo_consulta || tambem.join('\n') !== f.tambem.join('\n') || Boolean(outro.trim()));
  $effect(() => void (sujo = mudaNome || mudaResto));
  function poe(): void {
    const t = outro.replace(/[,;]/g, '').trim();
    if (t && !tambem.some((x) => x.toLowerCase() === t.toLowerCase())) tambem.push(t);
    outro = '';
  }
  async function feito(faz: () => Promise<Ficha>, diz: string): Promise<boolean> {
    let foi = false;
    indo = true;
    erro = '';
    try {
      onmudou(await faz());
      avisos.mostra(diz);
      foi = true;
    } catch (e) {
      const velha = ehErro(e, 'versao_antiga');
      erro = velha ? 'Alguém mexeu nesta ficha agora. Confira o que mudou e guarde de novo.' : recado(e);
      if (velha) onvelha();
    }
    indo = false;
    return foi;
  }
  /** O nome e a ficha se guardam em rotas diferentes. A versão que volta de uma vale para a outra. */
  const troca = async (muda: { nome?: string; ativo?: boolean }): Promise<Ficha> => {
    const x = await pede<{ nome: string; ativo: boolean; versao: number }>('PUT', `/convenios/${f.id}`, { versao: f.versao, nome: f.nome, ativo: f.ativo, ...muda });
    return { ...f, nome: x.nome, ativo: x.ativo, versao: x.versao };
  };
  const ansRuim = $derived(Boolean(v.ans.trim()) && !/^\d{6}$/.test(v.ans.trim()));
  async function guarda(): Promise<boolean> {
    poe();
    if (indo || v.nome.trim().length < 2 || ansRuim) return false;
    return feito(async () => {
      let x = f;
      const era = f.nome, novo = v.nome.trim();
      // O nome de antes continua nas planilhas e nas guias: fica como apelido, para seguir sendo achado.
      const nomes = era === novo ? [...tambem] : [...tambem.filter((t) => t.toLowerCase() !== novo.toLowerCase() && t.toLowerCase() !== era.toLowerCase()), era];
      const resto = mudaResto || mudaNome;
      if (mudaNome) onmudou((x = await troca({ nome: novo })));
      if (resto) x = await pede<Ficha>('PUT', `/convenios/${f.id}/ficha`, corpoFicha(x, { tambem: nomes, contato: v.contato.trim() || null, contrato_em: v.contrato || null, observacao: v.nota.trim() || null, registro_ans: v.ans.trim() || null, codigo_na_operadora: v.codigo.trim() || null, tipo_consulta: v.consulta || null }));
      tambem = nomes;
      return x;
    }, 'Cadastro guardado');
  }
</script>

<PorGuardar sujo={sujo && pode} {guarda} oque="o cadastro" />
<div class="dois">
  <form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda(); }}>
    <fieldset disabled={!pode} class="pilha">
      <label class="campo"><span>Nome</span><input class="entrada" maxlength="120" autocomplete="off" bind:value={v.nome} /></label>
      <div class="campo">
        <label for="tambem-dele">Também escrevem assim</label>
        <span class="nomes">{#each tambem as t (t)}<span class="nome">{t}{#if pode}<button type="button" aria-label="Tirar {t}" onclick={() => (tambem = tambem.filter((x) => x !== t))}>Tirar</button>{/if}</span>{/each}<input id="tambem-dele" maxlength="80" autocomplete="off" placeholder={tambem.length ? 'Outro nome' : 'Apelido, sigla ou nome antigo'} bind:value={outro} onkeydown={(e) => { if ((e.key === 'Enter' || e.key === ',') && outro.trim()) { e.preventDefault(); poe(); } else if (e.key === 'Backspace' && !outro) tambem.pop(); }} onblur={poe} /></span>
        <small>Planilha e ficha com um destes nomes já entram ligadas a ele.</small>
      </div>
      <label class="campo"><span>Com quem falar</span><input class="entrada" maxlength="300" autocomplete="off" placeholder="Nome, telefone ou portal" bind:value={v.contato} /></label>
      <label class="campo contrato"><span>Contrato desde</span><input class="entrada" type="date" bind:value={v.contrato} />{#if f.aniversario}<small>Faz aniversário em {diaCheio(f.aniversario)}, quando costuma ter reajuste.</small>{/if}</label>
      <section class="guia">
        <h3>O que vai em toda guia</h3>
        <label class="campo"><span>Registro na ANS</span><input class="entrada" inputmode="numeric" maxlength="6" autocomplete="off" placeholder="6 números" aria-invalid={ansRuim || undefined} bind:value={v.ans} /><small>{#if ansRuim}São 6 números.{:else}Está na carteirinha e no portal da operadora.{/if}</small></label>
        <label class="campo"><span>Código da clínica nele</span><input class="entrada" maxlength="14" autocomplete="off" placeholder="Como está no contrato" bind:value={v.codigo} /><small>O número de prestador que a operadora deu, ou o CNPJ.</small></label>
        <label class="campo toda"><span>Tipo de consulta de quem já veio antes</span><select class="entrada" bind:value={v.consulta}><option value="">Perguntar em cada guia</option><option value="1">1, Primeira consulta</option><option value="4">4, Por encaminhamento</option><option value="3">3, Pré-natal</option></select><small>Quem vem pela primeira vez e o retorno a Silvea já sabe.</small></label>
      </section>
      <label class="campo"><span>Observação</span><textarea class="entrada" rows="3" maxlength="1000" bind:value={v.nota}></textarea></label>
    </fieldset>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if pode}<button class="bt tinta" disabled={indo || !sujo || ansRuim || v.nome.trim().length < 2}>{#if indo}<span class="girando"></span>{/if}Guardar o cadastro</button>{/if}
  </form>
  <aside>
    {#if pode}<div class="aceita"><p><b>{f.ativo ? 'A clínica atende este convênio' : 'A clínica não atende mais'}</b><small>{f.ativo ? 'Ele aparece para escolher na ficha e ao marcar.' : 'O extrato continua aqui. Fichas antigas seguem com ele até alguém trocar.'}</small></p><button class="bt" disabled={indo || sujo} onclick={() => feito(() => troca({ ativo: !f.ativo }), f.ativo ? `${f.nome} saiu da lista` : `${f.nome} voltou à lista`)}>{f.ativo ? 'Deixar de atender' : 'Voltar a atender'}</button></div>{/if}
    <Aconteceu alvo={f.id} vazio="Nada mudou nesta ficha ainda." />
  </aside>
</div>

<style>
  .guia {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    gap: 12px 16px;
    padding: 14px 16px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .guia h3,
  .toda {
    grid-column: 1 / -1;
  }
  .dois {
    display: grid;
    grid-template-columns: minmax(0, 520px) minmax(0, 340px);
    gap: 20px 56px;
    align-items: start;
  }
  fieldset {
    min-width: 0;
  }
  form .tinta {
    justify-self: start;
    min-width: 200px;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .contrato .entrada {
    max-width: 200px;
  }
  .nomes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-height: var(--alvo-g);
    padding: 5px 6px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .nomes:focus-within {
    border-color: var(--tinta);
  }
  .nome {
    display: inline-flex;
    align-items: center;
    max-width: 100%;
    padding-left: 10px;
    border-radius: var(--r-p);
    background: var(--bandeja);
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .nome button {
    min-height: calc(var(--alvo) - 6px);
    padding: 0 10px;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .nome button:hover {
    color: var(--critico);
  }
  .nomes input {
    flex: 1;
    min-width: 130px;
    height: calc(var(--alvo) - 6px);
    padding: 0 6px;
    border: 0;
    outline: 0;
    background: none;
    font-weight: 400;
    font-size: max(14px, var(--campo));
  }
  .aceita {
    display: grid;
    gap: 12px;
    justify-items: start;
  }
  .aceita small {
    display: block;
    margin-top: 2px;
  }
  @media (max-width: 860px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
    form .tinta {
      justify-self: stretch;
    }
  }
</style>
