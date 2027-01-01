import { pal } from '../areas/palavras.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Cargo } from '../nucleo/tipos';

/** Cada permissão dita como a clínica fala. Quem decide o que ela abre é o servidor. */
export interface Perm { id: string; g: string; nome: string; diz: string; saude?: boolean;
  /** Só aparece onde este módulo está ligado. */
  modulo?: string;
  /** Existe no servidor e ainda não abre nada. Fica fora da tela, e quem já a tem continua com ela. */
  espera?: boolean }
export const GRUPOS: { v: string; t: string }[] = [
  { v: 'agenda', t: 'Agenda e balcão' },
  { v: 'pac', t: 'Cadastro' },
  { v: 'clin', t: 'Dado de saúde' },
  { v: 'fin', t: 'Dinheiro' },
  { v: 'fat', t: 'Convênios' },
  { v: 'dir', t: 'Direção' },
];
const p = (id: string, g: string, nome: string, diz: string): Perm => ({ id, g, nome, diz });
export const PERMS: Perm[] = [
  p('VerAgenda', 'agenda', 'Ver a agenda', 'A agenda, a fila do dia e a primeira tela.'),
  p('EditarAgenda', 'agenda', 'Marcar e remarcar', 'Marcar, remarcar e cancelar horário.'),
  p('MovimentarFila', 'agenda', 'Mover a fila', 'Registrar chegada, chamar e concluir. Não marca horário.'),
  p('ColherAssinaturaPaciente', 'agenda', 'Colher assinatura', 'Declaração, termo e link para o celular.'),
  p('RegistrarRotina', 'agenda', 'Registrar a rotina da vigilância', 'Temperatura, ocorrência, roteiro, validade e lote de esterilização.'),
  p('VerFichaPaciente', 'pac', 'Ver a ficha', 'Contato, convênio e autorizações. Nada do prontuário.'),
  p('EditarPaciente', 'pac', 'Cadastrar e mudar a ficha', 'Dados da ficha e o que a pessoa autorizou.'),
  p('VerDocumentos', 'pac', 'Abrir os documentos', 'Só as folhas que os outros acessos alcançam.'),
  { ...p('AnonimizarDados', 'pac', 'Anonimizar uma ficha', 'A pedido da própria pessoa. Não tem volta.'), espera: true },
  { id: 'VerProntuario', g: 'clin', nome: 'Ler o prontuário', get diz() { return `${pal.receita ? 'Evolução, alergias e receitas' : 'Evolução, medidas e documentos'}. Cada leitura fica registrada.`; }, saude: true },
  { ...p('EditarProntuario', 'clin', 'Escrever no prontuário', 'Evolução, alergias e medidas.'), saude: true },
  { id: 'Prescrever', g: 'clin', get nome() { return pal.receita ? 'Prescrever' : 'Assinar documentos'; }, get diz() { return pal.receita ? 'Receita, atestado e pedido de exame, com a própria assinatura.' : 'Atestado, relatório e laudo, com a própria assinatura.'; }, saude: true },
  { ...p('ChecarInfusao', 'clin', 'Checar a infusão', 'Afirma que o prescrito foi feito.'), saude: true, modulo: 'infusao' },
  p('VenderPacote', 'fin', 'Fazer orçamento', 'Montar, enviar e fechar.'),
  p('ReceberNoBalcao', 'agenda', 'Receber no balcão', 'Cobrar e receber de quem está na frente, sem ver o caixa da clínica.'),
  { id: 'VerFinanceiro', g: 'fin', nome: 'Ver o caixa', get diz() { return sessao.tem('repasses') ? 'Entradas, saídas, contas e repasses.' : 'Entradas, saídas e contas.'; } },
  p('EditarFinanceiro', 'fin', 'Lançar no caixa', 'Lançar, confirmar e cancelar.'),
  p('VerFaturamento', 'fat', 'Ver os convênios', 'Guias, pendências e lotes. Só leitura.'),
  p('LancarAtendimento', 'fat', 'Lançar atendimento', 'Cria a guia pela regra do convênio.'),
  p('BaixarGuia', 'fat', 'Dar baixa em guia', 'Registra que o convênio pagou.'),
  { ...p('EstornarBaixa', 'fat', 'Estornar uma baixa', 'Desfaz a baixa que outra pessoa deu.'), espera: true },
  p('RegistrarGlosa', 'fat', 'Registrar e contestar o que o convênio negou', 'É a glosa. Registrar abre o prazo da contestação.'),
  p('GerenciarLotesTiss', 'fat', 'Enviar lote ao convênio', 'Guia que foi num lote não entra em outro.'),
  { ...p('MarcarNaoConformidade', 'fat', 'Decidir não cobrar', 'Faz uma pendência sumir sem cobrar.'), espera: true },
  p('ConfigurarFaturamento', 'fat', 'Configurar convênios e preços', 'Vale para todos.'),
  { ...p('DispensarRodadaPendencias', 'fat', 'Entrar sem resolver pendências', 'Para quem confere, não para quem cobra.'), espera: true },
  p('VerIndicadores', 'dir', 'Ver os números', 'Direção, relatórios e opinião de quem é atendido.'),
  p('DefinirMetas', 'dir', 'Definir as metas', 'Criar e mudar o alvo do mês.'),
  p('GerenciarCampanhas', 'dir', 'Cuidar das mensagens', 'Confirmação, pesquisa e retorno.'),
  p('GerenciarEquipe', 'dir', 'Cuidar da rotina', 'Horários, feriados, mural, estoque e tarefas de todos.'),
  p('GerenciarUsuarios', 'dir', 'Dar e tirar acessos', 'Criar pessoa, mudar cargo e encerrar acesso.'),
  p('VerAuditoria', 'dir', 'Ler o histórico', 'Quem fez o quê, e a que horas.'),
  p('DesfazerDosOutros', 'dir', 'Desfazer o que outra pessoa fez', 'Também o que ficou de outro dia. O próprio passo, no dia, cada um desfaz.'),
  p('GerenciarLigacoes', 'dir', 'Ligar a outros sistemas', 'Chaves, avisos, calendário e WhatsApp da clínica.'),
  p('ConfigurarModulos', 'dir', 'Configurar o sistema', 'Recursos, regras e ajustes da clínica.'),
];
/** As que fazem alguma coisa hoje: só estas a tela oferece e conta. */
export const OFERECE = PERMS.filter((x) => !x.espera);
export const conta = (ids: string[]): number => ids.filter((x) => OFERECE.some((y) => y.id === x)).length;
const A = ['VerAgenda', 'MovimentarFila', 'VerFichaPaciente'];
/** O ponto de partida de cada cargo, igual ao servidor. */
export const DO_CARGO: Record<Cargo, string[]> = {
  Recepcao: [...A, 'EditarAgenda', 'EditarPaciente', 'VerDocumentos', 'VenderPacote', 'LancarAtendimento', 'ColherAssinaturaPaciente', 'GerenciarCampanhas', 'ReceberNoBalcao', 'RegistrarRotina'],
  Profissional: [...A, 'VerProntuario', 'EditarProntuario', 'VerDocumentos', 'ColherAssinaturaPaciente', 'Prescrever', 'RegistrarRotina'],
  Enfermagem: [...A, 'VerProntuario', 'ColherAssinaturaPaciente', 'ChecarInfusao', 'RegistrarRotina'],
  Financeiro: ['VerAgenda', 'VerFichaPaciente', 'VerDocumentos', 'VenderPacote', 'VerFinanceiro', 'EditarFinanceiro', 'ReceberNoBalcao'],
  Gerencia: PERMS.filter((x) => !x.saude).map((x) => x.id),
};
export const DIZ_CARGO: Record<Cargo, string> = {
  Recepcao: 'Marca, recebe, cadastra e faz orçamento',
  get Profissional() { return pal.receita ? 'Atende, prescreve e assina' : 'Atende, escreve e assina'; },
  get Enfermagem() { return pal.apoio === 'Enfermagem' ? 'Prepara, checa e lê o prontuário' : 'Prepara a sala e lê o prontuário'; },
  Financeiro: 'Cuida do caixa e dos orçamentos',
  Gerencia: 'Cuida da casa, sem ler prontuário',
};
/** `atende`: a gerente que também tem agenda lê e escreve prontuário enquanto atender. */
export interface Acesso { cargo: Cargo; mais: string[]; menos: string[]; atende?: boolean }
const doCargo = (a: Acesso, id: string): boolean => DO_CARGO[a.cargo].includes(id) || (a.cargo === 'Gerencia' && Boolean(a.atende) && DO_CARGO.Profissional.includes(id));
export type Estado = 'cargo' | 'mais' | 'menos' | 'nao';
export const estado = (a: Acesso, id: string): Estado => (a.mais.includes(id) ? 'mais' : a.menos.includes(id) ? 'menos' : doCargo(a, id) ? 'cargo' : 'nao');
export const efetivas = (a: Acesso): string[] => PERMS.filter((x) => ['cargo', 'mais'].includes(estado(a, x.id))).map((x) => x.id);
/** Liga ou desliga uma, sempre dizendo a diferença em relação ao cargo. */
export function vira(a: Acesso, id: string): Acesso {
  const e = estado(a, id);
  if (e === 'mais') return { ...a, mais: a.mais.filter((x) => x !== id) };
  if (e === 'menos') return { ...a, menos: a.menos.filter((x) => x !== id) };
  return e === 'cargo' ? { ...a, menos: [...a.menos, id] } : { ...a, mais: [...a.mais, id] };
}
/** Trocar de cargo guarda só a diferença que ainda é diferença. */
export const noCargo = (a: Acesso, cargo: Cargo): Acesso => ({ cargo, mais: a.mais.filter((x) => !DO_CARGO[cargo].includes(x)), menos: a.menos.filter((x) => DO_CARGO[cargo].includes(x)), ...(a.atende && { atende: true }) });
/** O que a pessoa tem além do cargo dela, com o nome que a tela usa. */
export const aMais = (a: Acesso): string[] => OFERECE.filter((x) => a.mais.includes(x.id)).map((x) => x.nome);
/** Na troca de cargo, o que já era a mais só fica se alguém disser que fica. O servidor tira quando a resposta não vai. */
export const extrasFicam = (novo: Acesso, antes: Acesso): boolean => novo.cargo !== antes.cargo && novo.mais.some((x) => antes.mais.includes(x));
export const igual = (a: Acesso, b: Acesso): boolean => a.cargo === b.cargo && [...a.mais].sort().join() === [...b.mais].sort().join() && [...a.menos].sort().join() === [...b.menos].sort().join();

/** Quem está mexendo no acesso de outra pessoa. */
export interface QuemDa { cargo: Cargo; tem: string[] }
/** Só a gerência dá o que ela mesma não tem, e só ela dá a chave da casa. O servidor recusa do mesmo jeito. */
export const podeDar = (q: QuemDa, id: string): boolean => q.cargo === 'Gerencia' || (id !== 'GerenciarUsuarios' && q.tem.includes(id));
/** Deixar a pessoa com este acesso, contando só o que ela ganha. `antes` nulo é pessoa nova. */
export function podeDeixar(q: QuemDa, a: Acesso, antes: Acesso | null): boolean {
  if (q.cargo === 'Gerencia') return true;
  const tinha = antes ? efetivas(antes) : [];
  const fica = efetivas(a);
  return a.cargo !== 'Gerencia' && !fica.includes('GerenciarUsuarios') && fica.every((x) => tinha.includes(x) || podeDar(q, x));
}
/** Combinações que pedem um segundo olhar. Avisam, não proíbem. */
export function alertas(a: Acesso): { id: string; titulo: string; texto: string; tira: string }[] {
  const t = new Set(efetivas(a));
  const r: { id: string; titulo: string; texto: string; tira: string }[] = [];
  if (!a.atende && t.has('VerProntuario') && (a.cargo === 'Recepcao' || a.cargo === 'Financeiro' || a.cargo === 'Gerencia')) r.push({ id: 'saude', titulo: 'Lê dado de saúde sem atender', texto: 'Só faz sentido se esta pessoa também cuida de paciente. Cada leitura fica no histórico.', tira: 'VerProntuario' });
  if (t.has('Prescrever') && t.has('ChecarInfusao')) r.push({ id: 'duas', titulo: 'Prescreve e checa', texto: 'Na infusão são duas pessoas: quem prescreve não checa a própria folha.', tira: 'ChecarInfusao' });
  if (a.cargo !== 'Gerencia' && a.cargo !== 'Financeiro' && t.has('VenderPacote') && t.has('EditarFinanceiro')) r.push({ id: 'caixa', titulo: 'Vende e também lança no caixa', texto: 'Peça para outra pessoa conferir o fechamento do dia.', tira: 'EditarFinanceiro' });
  if (a.cargo !== 'Gerencia' && t.has('GerenciarUsuarios')) r.push({ id: 'chave', titulo: 'Pode dar acesso a outras pessoas', texto: 'É a chave da casa. Em geral fica só com a gerência.', tira: 'GerenciarUsuarios' });
  return r;
}

const PALAVRAS = ['lago', 'pedra', 'folha', 'ponte', 'nuvem', 'milho', 'barco', 'areia', 'campo', 'verde', 'janela', 'vento', 'trilha', 'fonte', 'praia', 'serra', 'limao', 'canto', 'farol', 'ninho', 'cesta', 'ramo', 'telha', 'rio', 'manga', 'pinho', 'corda', 'vela', 'monte', 'garoa', 'cacto', 'forno'];
/** Senha para ditar ao telefone: três palavras e três números. A pessoa troca depois. */
export function senhaNova(sorteia: (n: number) => number = (n) => crypto.getRandomValues(new Uint32Array(1))[0]! % n): string {
  return [...Array.from({ length: 3 }, () => PALAVRAS[sorteia(PALAVRAS.length)]!), String(100 + sorteia(900))].join('-');
}
