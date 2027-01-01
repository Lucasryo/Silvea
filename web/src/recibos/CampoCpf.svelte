<script lang="ts">
  import { cpf } from '../pacientes/diz';
  import { cpfCerto } from './regra';

  /** O CPF que falta, pedido onde a falta aparece. `vale` é falso só com número errado: vazio deixa seguir. */
  interface Props { de: string; v: string; vale?: boolean; diz?: string; foco?: boolean }
  let { de, v = $bindable(), vale = $bindable(true), diz = 'Sem CPF, o recibo não serve para o imposto de renda.', foco = false }: Props = $props();
  const id = $props.id();
  let saiu = $state(false);
  const ruim = $derived(v.trim() !== '' && !cpfCerto(v));
  const acusa = $derived(ruim && (saiu || v.length === 14));
  $effect(() => {
    vale = !ruim;
  });
</script>

<label class="campo"><span>CPF de {de}</span><input class="entrada" inputmode="numeric" maxlength="14" autocomplete="off" data-foco={foco || undefined} aria-invalid={acusa ? 'true' : undefined} aria-describedby={id} value={v} oninput={(e) => { v = cpf(e.currentTarget.value); e.currentTarget.value = v; saiu = false; }} onblur={() => (saiu = true)} />
  <small {id} class={acusa ? 'erro' : 'apoio'} role={acusa ? 'alert' : undefined}>{acusa ? 'Confira os números do CPF.' : v ? 'Fica guardado na ficha.' : diz}</small></label>
