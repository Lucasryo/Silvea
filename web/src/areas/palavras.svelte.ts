/** Quem a clínica atende. As duas palavras são masculinas: artigo, "este" e "novo" servem para as duas. */
interface Palavras { um: string; uns: string; dono: string; donos: string }
const GENTE: Palavras = { um: 'paciente', uns: 'pacientes', dono: 'paciente', donos: 'pacientes' };
/** `dono` é quem recebe o recado, assina e responde. Do animal, é o tutor. */
const BICHO: Palavras = { um: 'animal', uns: 'animais', dono: 'tutor', donos: 'tutores' };
const grande = (t: string): string => t[0]!.toUpperCase() + t.slice(1);

/** Sai do módulo, que já veio com a sessão: ninguém espera pedido nenhum para ler o menu. */
class Fala {
  bicho = $state(false);
  #p = $derived(this.bicho ? BICHO : GENTE);
  get um(): string { return this.#p.um; }
  get uns(): string { return this.#p.uns; }
  get dono(): string { return this.#p.dono; }
  get donos(): string { return this.#p.donos; }
  get Um(): string { return grande(this.#p.um); }
  get Uns(): string { return grande(this.#p.uns); }
  get Dono(): string { return grande(this.#p.dono); }
}
export const pal = new Fala();
