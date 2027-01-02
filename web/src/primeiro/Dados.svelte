<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { cep, cnpjOuCpf, numaLinha, type FichaBase, type Valores } from '../cadastro/campos';
  import { leEndereco } from '../cadastro/endereco';
  import { grava } from '../cadastro/grava';
  import { naFolha } from '../cadastro/campos';
  import { leRegistro } from '../cadastro/registro';
  import { faltaNoPapel } from './passos';
  import { pal } from '../areas/palavras.svelte';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import type { Conta } from '../ligacoes/assinatura';
  import { daCompra, mesmaPessoa } from './compra';
  import { telefone } from '../pacientes/diz';
  import { lista, primeiro } from '../nucleo/texto';

  /** O que sai em todo papel, em poucas respostas. O endereço se escreve ou se cola numa linha só. */
  interface Props { f: FichaBase; /** Quem está na tela e atende: o nome já veio da abertura, e o registro vai também para a ficha de quem assina. */ eu?: { id: Id; nome: string; conselho: string | null } | undefined; /** Falta o registro dela na ficha de quem atende. */ falta: boolean; vivo: { nome: string; lugar: string }; onguardou: (f: FichaBase, registrou: boolean) => void }
  const { f, eu, falta, vivo, onguardou }: Props = $props();
  const s = (k: string): string => (typeof f[k] === 'string' ? (f[k] as string) : '');
  // svelte-ignore state_referenced_locally
  let v = $state({ nome: s('nome'), lugar: numaLinha(f) || s('endereco'), empresa: cnpjOuCpf(s('cnpj') || s('cpf')), telefone: telefone(s('telefone')), tecnico: s('responsavel_nome') || (eu?.nome ?? ''), registro: s('responsavel_registro') || (s('responsavel_nome') ? '' : (eu?.conselho ?? '')), meu: '' });
  // svelte-ignore state_referenced_locally
  const lugarDeAntes = v.lugar;
  let forma = $state<HTMLFormElement>();
  let erro = $state('');
  let indo = $state(false);
  /** Depois de guardar, o campo que ainda faz falta diz isso nele mesmo. */
  let guardou = $state(false);
  const faltando = $derived(guardou ? faltaNoPapel(f) : []);
  const faz = (k: string): boolean => faltando.includes(k);
  /** O endereço entrou pelo que se disse na compra, e a pessoa confere. */
  let veioDaCompra = $state(false);
  onMount(() => {
    if (v.lugar || !sessao.pode('ConfigurarModulos')) return;
    void le<Conta>('/assinatura').then(({ nota }) => {
      // Quem já começou a escrever manda.
      if (!nota || v.lugar) return;
      const c = daCompra(nota);
      v.lugar = c.lugar;
      v.empresa ||= c.empresa;
      veioDaCompra = Boolean(c.lugar);
    }, () => {});
  });
  const e = $derived(leEndereco(v.lugar));
  const mudouLugar = $derived(v.lugar.trim() !== lugarDeAntes);
  /** A responsável é a própria pessoa: um registro só serve para os dois lugares. */
  const mesma = $derived(!eu || mesmaPessoa(v.tecnico, eu.nome));
  const exemplo = $derived(pal.conselho && `${pal.conselho} 000000 SP`);
  const PARTES = [['rua', 'Rua'], ['numero', 'Número'], ['complemento', 'Complemento'], ['bairro', 'Bairro'], ['cidade', 'Cidade'], ['uf', 'Estado'], ['cep', 'CEP']] as const;
  $effect(() => {
    vivo.nome = v.nome.trim();
    vivo.lugar = v.lugar.trim();
  });
  /** Sozinha ou com equipe, a clínica pode não ter empresa: onze números são o CPF de quem recebe, e vão para o campo dele. */
  function empresa(x: string): Valores {
    if (x === (s('cnpj') || s('cpf'))) return {};
    // O CPF só sai quando era ele que estava escrito aqui. De quem tem os dois, ninguém o apaga sem ver.
    return /^\d{11}$/.test(x) ? { cpf: x, cnpj: null } : { cnpj: x || null, ...(!s('cnpj') && s('cpf') && { cpf: null }) };
  }
  async function guarda(ev: SubmitEvent): Promise<void> {
    ev.preventDefault();
    if (v.nome.trim().length < 2) return void (erro = 'Escreva o nome da clínica.');
    if (mudouLugar && v.lugar.trim() && !(e.rua && e.cidade && e.uf)) return void (erro = 'No endereço faltou a rua, a cidade ou o estado.');
    // A ficha de quem assina guarda conselho, número e estado, cada um no seu lugar.
    const dito = falta && eu ? (mesma ? v.registro : v.meu).trim() : '';
    const lido = leRegistro(dito, pal.conselho);
    if (dito && lido.pede) return void (erro = lido.pede);
    // O da própria pessoa sai igual nos dois lugares do papel.
    if (dito && mesma) v.registro = `${lido.conselho} ${lido.numero} ${lido.uf}`;
    indo = true;
    erro = '';
    const de = (k: string, novo: string): Valores => (novo.trim() === s(k) ? {} : { [k]: novo.trim() || null });
    const nu = (t: string): string => t.replace(/[^0-9A-Z]/gi, '').toUpperCase();
    const muda: Valores = { ...(mudouLugar && Object.fromEntries(PARTES.map(([k]) => [k, e[k] ?? null]))), ...empresa(nu(v.empresa)), ...(nu(v.telefone) !== nu(s('telefone')) && { telefone: v.telefone.trim() || null }), ...de('responsavel_nome', v.tecnico), ...de('responsavel_registro', v.registro) };
    try {
      let n = f;
      if (Object.keys(muda).length) n = await grava('/clinica/dados', n, muda);
      if (v.nome.trim() !== s('nome')) n = await grava('/clinica/dados', n, { nome: v.nome.trim() });
      if (dito) {
        const r = `/profissionais/${eu!.id}/ficha`;
        await grava(r, await le<FichaBase>(r), { conselho: lido.conselho, numero: lido.numero, uf: lido.uf });
        await sessao.mudou(sessao.eu?.usuario.id).catch(() => {});
      }
      guardou = true;
      onguardou(n, Boolean(dito));
      await tick();
      if (faltando.length || falta) forma?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

{#snippet aviso(sim: boolean, t: string)}{#if sim}<small class="falta surge">{t}</small>{/if}{/snippet}
<form class="pilha" bind:this={forma} onsubmit={guarda}>
  <label class="campo"><span>Nome da clínica</span><input class="entrada" maxlength="80" required autocomplete="organization" bind:value={v.nome} /></label>
  <div class="campo"><label for="onde">Endereço</label><input id="onde" class="entrada" maxlength="240" autocomplete="off" placeholder="Rua das Acácias 120, Centro, São Paulo SP, 01310-100" aria-describedby="partes" aria-invalid={faz('endereco') || undefined} bind:value={v.lugar} />{@render aviso(faz('endereco'), 'Falta o endereço. A farmácia não aceita a receita sem ele.')}
    <div id="partes" class="partes" aria-live="polite">{#if mudouLugar && v.lugar.trim()}{#each PARTES.filter(([k]) => e[k]) as [k, t] (k)}<span class="surge"><small>{t}</small>{k === 'cep' ? cep(e[k]!) : e[k]}</span>{/each}{:else if !v.lugar}<small>Escreva ou cole numa linha só. Eu separo as partes.</small>{/if}{#if veioDaCompra && mudouLugar}<small class="surge">Veio da compra. Troque, se a clínica fica em outro lugar.</small>{/if}</div></div>
  <div class="par"><label class="campo"><span>{pal.sozinho ? 'CNPJ ou CPF' : 'CNPJ, ou CPF de quem recebe'}</span><input class="entrada" inputmode="numeric" maxlength="18" autocomplete="off" placeholder={pal.sozinho ? '000.000.000-00' : '00.000.000/0000-00'} value={v.empresa} oninput={(x) => (v.empresa = x.currentTarget.value = cnpjOuCpf(x.currentTarget.value))} aria-invalid={faz('cnpj') || undefined} />{@render aviso(faz('cnpj'), `Falta o ${naFolha('cnpj')}.`)}{#if /^[\d.-]{14}$/.test(v.empresa)}<small class="surge">O CPF sai só em recibo, com o nome de quem recebeu.</small>{/if}</label>
    <label class="campo"><span>Telefone <em>(opcional)</em></span><input class="entrada" type="tel" maxlength="30" autocomplete="off" placeholder="(11) 90000-0000" value={v.telefone} oninput={(x) => (v.telefone = x.currentTarget.value = telefone(x.currentTarget.value))} /></label></div>
  <div class="par"><label class="campo"><span>{pal.sozinho ? 'O seu nome, como sai no papel' : 'Responsável técnico'}</span><input class="entrada" maxlength="160" autocomplete="off" aria-invalid={faz('responsavel_nome') || undefined} bind:value={v.tecnico} />{@render aviso(faz('responsavel_nome'), 'Falta o nome de quem responde pela clínica.')}</label>
    <label class="campo"><span>{pal.sozinho ? 'O seu registro' : 'Registro dessa pessoa'}</span><input class="entrada" maxlength="40" autocomplete="off" placeholder={exemplo} aria-invalid={faz('responsavel_registro') || (guardou && falta && mesma) || undefined} bind:value={v.registro} />{@render aviso(faz('responsavel_registro') || (guardou && falta && mesma), 'Falta o registro. Sem ele ninguém assina.')}</label></div>
  {#if falta && !mesma}<label class="campo surge"><span>O seu registro, {primeiro(eu!.nome)}</span><input class="entrada" maxlength="40" autocomplete="off" placeholder={exemplo} aria-invalid={(guardou && falta) || undefined} bind:value={v.meu} /><small>Você também assina: ele sai no que é seu.</small></label>{/if}
  {#if guardou && (faltando.length || falta) && !erro && !indo}<p class="falta surge" role="status">Guardado. Ainda falta {lista([...(falta && !faltando.includes('responsavel_registro') ? ['o seu registro'] : []), ...faltando.map(naFolha)])}.</p>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <div class="pe"><button class="bt tinta grande" disabled={indo}>Guardar e seguir</button></div>
</form>

<style>
  .par {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }
  .partes {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    min-height: 34px;
    padding-top: 6px;
    font-size: 13px;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .falta {
    color: var(--atencao);
    font-weight: 500;
  }
  em {
    color: var(--tinta-2);
    font-style: normal;
    font-weight: 400;
  }
  span small {
    display: block;
    font-size: 11.5px;
  }
  .campo > label {
    display: block;
  }
  .pe {
    display: flex;
    justify-content: flex-end;
  }
  @media (max-width: 560px) {
    .par {
      grid-template-columns: 1fr;
    }
  }
</style>
