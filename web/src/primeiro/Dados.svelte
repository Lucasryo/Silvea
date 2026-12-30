<script lang="ts">
  import { cep, cnpj, cnpjOuCpf, numaLinha, type FichaBase, type Valores } from '../cadastro/campos';
  import { leEndereco } from '../cadastro/endereco';
  import { grava } from '../cadastro/grava';
  import { pal } from '../areas/palavras.svelte';
  import { recado } from '../nucleo/api';
  import { telefone } from '../pacientes/diz';

  /** O que sai em todo papel, em cinco respostas. O endereço se escreve ou se cola numa linha só. */
  interface Props { f: FichaBase; /** Quem trabalha sozinho já disse nome e registro ao abrir a clínica: aqui só confere. */ eu?: { nome: string; conselho: string | null } | undefined; vivo: { nome: string; lugar: string }; onguardou: (f: FichaBase) => void }
  const { f, eu, vivo, onguardou }: Props = $props();
  const s = (k: string): string => (typeof f[k] === 'string' ? (f[k] as string) : '');
  // svelte-ignore state_referenced_locally
  let v = $state({ nome: s('nome'), lugar: numaLinha(f) || s('endereco'), empresa: pal.sozinho ? cnpjOuCpf(s('cnpj') || s('cpf')) : cnpj(s('cnpj')), telefone: telefone(s('telefone')), tecnico: s('responsavel_nome') || (eu?.nome ?? ''), registro: s('responsavel_registro') || (s('responsavel_nome') ? '' : (eu?.conselho ?? '')) });
  // svelte-ignore state_referenced_locally
  const lugarDeAntes = v.lugar;
  let erro = $state('');
  let indo = $state(false);
  const e = $derived(leEndereco(v.lugar));
  const mudouLugar = $derived(v.lugar.trim() !== lugarDeAntes);
  const PARTES = [['rua', 'Rua'], ['numero', 'Número'], ['complemento', 'Complemento'], ['bairro', 'Bairro'], ['cidade', 'Cidade'], ['uf', 'Estado'], ['cep', 'CEP']] as const;
  $effect(() => {
    vivo.nome = v.nome.trim();
    vivo.lugar = v.lugar.trim();
  });
  /** Quem trabalha sozinha pode não ter empresa: onze números são o CPF, e vão para o campo dele. */
  function empresa(x: string): Valores {
    if (x === (s('cnpj') || (pal.sozinho ? s('cpf') : ''))) return {};
    return pal.sozinho && /^\d{11}$/.test(x) ? { cpf: x, cnpj: null } : { cnpj: x || null, ...(pal.sozinho && s('cpf') && { cpf: null }) };
  }
  async function guarda(ev: SubmitEvent): Promise<void> {
    ev.preventDefault();
    if (v.nome.trim().length < 2) return void (erro = 'Escreva o nome da clínica.');
    if (mudouLugar && v.lugar.trim() && !(e.rua && e.cidade && e.uf)) return void (erro = 'No endereço faltou a rua, a cidade ou o estado.');
    indo = true;
    erro = '';
    const de = (k: string, novo: string): Valores => (novo.trim() === s(k) ? {} : { [k]: novo.trim() || null });
    const nu = (t: string): string => t.replace(/[^0-9A-Z]/gi, '').toUpperCase();
    const muda: Valores = { ...(mudouLugar && Object.fromEntries(PARTES.map(([k]) => [k, e[k] ?? null]))), ...empresa(nu(v.empresa)), ...(nu(v.telefone) !== nu(s('telefone')) && { telefone: v.telefone.trim() || null }), ...de('responsavel_nome', v.tecnico), ...de('responsavel_registro', v.registro) };
    try {
      let n = f;
      if (Object.keys(muda).length) n = await grava('/clinica/dados', n, muda);
      if (v.nome.trim() !== s('nome')) n = await grava('/clinica/dados', n, { nome: v.nome.trim() });
      onguardou(n);
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<form class="pilha" onsubmit={guarda}>
  <label class="campo"><span>Nome da clínica</span><input class="entrada" maxlength="80" required autocomplete="organization" bind:value={v.nome} /></label>
  <div class="campo"><label for="onde">Endereço</label><input id="onde" class="entrada" maxlength="240" autocomplete="off" placeholder="Rua das Acácias 120, Centro, São Paulo SP, 01310-100" aria-describedby="partes" bind:value={v.lugar} />
    <div id="partes" class="partes" aria-live="polite">{#if mudouLugar && v.lugar.trim()}{#each PARTES.filter(([k]) => e[k]) as [k, t] (k)}<span class="surge"><small>{t}</small>{k === 'cep' ? cep(e[k]!) : e[k]}</span>{/each}{:else if !v.lugar}<small>Escreva ou cole numa linha só. Eu separo as partes.</small>{/if}</div></div>
  <div class="par"><label class="campo"><span>{pal.sozinho ? 'CNPJ ou CPF' : 'CNPJ'}</span><input class="entrada" inputmode="numeric" maxlength="18" autocomplete="off" placeholder={pal.sozinho ? '000.000.000-00' : '00.000.000/0000-00'} value={v.empresa} oninput={(x) => (v.empresa = x.currentTarget.value = (pal.sozinho ? cnpjOuCpf : cnpj)(x.currentTarget.value))} /></label>
    <label class="campo"><span>Telefone</span><input class="entrada" type="tel" maxlength="16" autocomplete="off" placeholder="(11) 90000-0000" value={v.telefone} oninput={(x) => (v.telefone = x.currentTarget.value = telefone(x.currentTarget.value))} /></label></div>
  <div class="par"><label class="campo"><span>{pal.sozinho ? 'O seu nome, como sai no papel' : 'Responsável técnico'}</span><input class="entrada" maxlength="160" autocomplete="off" bind:value={v.tecnico} /></label>
    <label class="campo"><span>{pal.sozinho ? 'O seu registro' : 'Registro dessa pessoa'}</span><input class="entrada" maxlength="40" autocomplete="off" placeholder={pal.conselho && `${pal.conselho} 000000 SP`} bind:value={v.registro} /></label></div>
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
