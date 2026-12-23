/** Quem a clínica atende. As duas palavras são masculinas: artigo, "este" e "novo" servem para as duas. */
interface Palavras { um: string; uns: string; dono: string; donos: string }
const GENTE: Palavras = { um: 'paciente', uns: 'pacientes', dono: 'paciente', donos: 'pacientes' };
/** `dono` é quem recebe o recado, assina e responde. Do animal, é o tutor. */
const BICHO: Palavras = { um: 'animal', uns: 'animais', dono: 'tutor', donos: 'tutores' };
const grande = (t: string): string => t[0]!.toUpperCase() + t.slice(1);

/** Sai do tipo da clínica, que já veio com a sessão: ninguém espera pedido nenhum para ler o menu. */
class Fala {
  bicho = $state(false);
  /** Consulta ou sessão, como a profissão fala. */
  ato = $state<'consulta' | 'sessão'>('consulta');
  /** Quem atende sem recepção não tem ninguém "na recepção": a pessoa está esperando. */
  sozinho = $state(false);
  /** A sigla do conselho da profissão. Vazia quando ela não tem um. */
  conselho = $state('CRM');
  /** A profissão receita remédio. Sem isto, a tela fala de documento e nunca de receita. */
  receita = $state(true);
  /** Quem ajuda quem atende. Enfermagem é da clínica médica. */
  apoio = $state<'Enfermagem' | 'Auxiliar'>('Enfermagem');
  #p = $derived(this.bicho ? BICHO : GENTE);
  get espera(): string { return this.sozinho ? 'esperando' : 'na recepção'; }
  get Espera(): string { return grande(this.espera); }
  get um(): string { return this.#p.um; }
  get uns(): string { return this.#p.uns; }
  get dono(): string { return this.#p.dono; }
  get donos(): string { return this.#p.donos; }
  get Ato(): string { return grande(this.ato); }
  get Um(): string { return grande(this.#p.um); }
  get Uns(): string { return grande(this.#p.uns); }
  get Dono(): string { return grande(this.#p.dono); }
}
export const pal = new Fala();
