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
  /** A folha assinada é prescrição de cuidado, sem remédio: aqui ninguém lê receita. */
  cuidado = $state(false);
  /** Quem ajuda quem atende. Enfermagem é da clínica médica. */
  apoio = $state<'Enfermagem' | 'Auxiliar'>('Enfermagem');
  #p = $derived(this.bicho ? BICHO : GENTE);
  get espera(): string { return this.sozinho ? 'esperando' : 'na recepção'; }
  get Espera(): string { return grande(this.espera); }
  get um(): string { return this.#p.um; }
  get uns(): string { return this.#p.uns; }
  get dono(): string { return this.#p.dono; }
  get donos(): string { return this.#p.donos; }
  /** Quem é atendido, onde a tela conta gente: três pessoas, ou três animais. */
  get pessoa(): string { return this.bicho ? 'animal' : 'pessoa'; }
  get pessoas(): string { return this.bicho ? 'animais' : 'pessoas'; }
  get outra(): string { return this.bicho ? 'outro animal' : 'outra pessoa'; }
  get Ato(): string { return grande(this.ato); }
  get Um(): string { return grande(this.#p.um); }
  get Uns(): string { return grande(this.#p.uns); }
  get Dono(): string { return grande(this.#p.dono); }
}
export const pal = new Fala();

/** O nome da folha assinada, na fala da profissão: onde não há remédio, receita se lê prescrição. */
export const naFolha = (t: string): string =>
  pal.cuidado ? t.replace(/\breceita(s?)\b/gi, (m, s: string) => { const n = s ? 'prescrições' : 'prescrição'; return m[0] === 'R' ? grande(n) : n; }) : t;

/**
 * O que o servidor escreve igual para todas as profissões, com as palavras desta. `quem` diz de quem a frase fala:
 * de quem é atendido, ou de quem recebe o recado, assina e responde.
 */
export function naFala(t: string, quem: 'um' | 'dono' = 'um'): string {
  const como = (era: string, novo: string): string => (era[0] === era[0]!.toUpperCase() ? grande(novo) : novo);
  if (pal.bicho) t = t.replace(/\bpaciente(s?)\b/gi, (m, s: string) => como(m, quem === 'um' ? (s ? pal.uns : pal.um) : s ? pal.donos : pal.dono));
  if (pal.ato === 'sessão') t = t.replace(/\bconsulta(s?)\b/gi, (m, s: string) => como(m, s ? 'sessões' : 'sessão'));
  if (pal.sozinho) t = t.replace(/\b(a) recepção\b/gi, (_, a: string) => (a === 'A' ? 'Você' : 'você'));
  return t;
}

/** Como cada um se chama, para a busca achar pela palavra de quem procura. Não aparece em tela. */
export const QUEM_TRABALHA = 'medico dentista nutricionista psicologo fisioterapeuta fonoaudiologo enfermeiro veterinario esteticista podologo secretaria recepcionista';
