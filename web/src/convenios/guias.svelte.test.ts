// @vitest-environment happy-dom
import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le, pede } = vi.hoisted(() => ({ le: vi.fn(), pede: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le, pede }));

import { reais } from '../nucleo/dinheiro';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Comeca, { type Pronto } from './Comeca.svelte';
import { faltaValor } from './comeca';
import { combinado } from './regra';
import type { Guia } from './guia';
import Guias from './Guias.svelte';
import PapelDaGuia from './PapelDaGuia.svelte';
import { opcoes } from './opcoes.svelte';
import PopGlosa from './PopGlosa.svelte';
import PopLote from './PopLote.svelte';
import Regras from './Regras.svelte';
import type { Ficha } from './tipos';

const ficha = (x: Partial<Ficha> = {}): Ficha => ({
  id: 'v1', nome: 'Convênio Exemplo', ativo: true, tambem: [], contato: null, dia_entrega: null, enviar_em: null, contestar_em: null, responde_em: null, paga_em: null, dias_uteis: false, cai_no_util: false,
  contrato_em: null, observacao: null, registro_ans: null, codigo_na_operadora: null, tipo_consulta: null, retencoes: [], aniversario: null, versao: 1, motivos: [],
  servicos: [{ procedimento_id: 's1', nome: 'Consulta', tabela: 30_000, pede_senha: false, papel: null, codigo: null, tabela_tiss: null, guia: null, preco: null, desde: null, depois: null, depois_em: null }], ...x,
});
const guia = (id: string, x: Partial<Guia> = {}): Guia => ({
  id, numero: id, versao: 1, consulta: true, convenio_id: 'v1', convenio: 'Convênio Exemplo', producao_id: `l${id}`, compromisso_id: null, paciente_id: `p${id}`, paciente: `Pessoa ${id}`, profissional_id: 'm', profissional: 'Dra. Exemplo',
  servico: 'Consulta', dia: '2026-12-21', valor: 21_000, entregue: false, digitada_em: null, digitada_por: null, faltam: [],
  secoes: [{ titulo: '', linhas: [[{ n: '2', nome: 'Nº da guia no prestador', valor: id, tam: 20, onde: 'guia', falta: false, confira: false, mudou: false, muda: false }, { n: '4', nome: 'Número da carteira', valor: `000${id}`, tam: 20, onde: 'paciente', falta: false, confira: false, mudou: false, muda: true }]] }], ...x,
});
let tela: Record<string, unknown> | undefined;
const copiado: string[] = [];
const abre = <P extends Record<string, unknown>>(c: Component<P>, props: P): void => void (tela = mount(c, { target: document.body, props }) as Record<string, unknown>);
const texto = (): string => document.body.textContent.replace(/\s+/g, ' ');
const mostra = (t: string): Promise<void> => vi.waitFor(() => {
  flushSync();
  expect(texto()).toContain(t);
}, 5_000);
const botao = (t: string): HTMLButtonElement => {
  const b = [...document.querySelectorAll('button')].filter((x) => x.textContent.trim() === t);
  if (b.length !== 1) throw new Error(`"${t}": ${[...document.querySelectorAll('button')].map((x) => x.textContent.trim()).join(' | ')}`);
  return b[0]!;
};
function escreve(e: HTMLInputElement, v: string): void {
  e.value = v;
  e.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}
const campo = (rotulo: string): HTMLInputElement => [...document.querySelectorAll('label')].find((l) => l.textContent.trim().startsWith(rotulo))!.querySelector('input')!;

beforeEach(() => {
  copiado.length = 0;
  opcoes.itens = null;
  le.mockReset();
  pede.mockReset();
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async (t: string) => void copiado.push(t) } });
  sessao.eu = { permissoes: ['VerFaturamento', 'VerFinanceiro', 'ConfigurarFaturamento', 'GerenciarLotesTiss', 'EditarFinanceiro', 'BaixarGuia', 'ReceberNoBalcao'], modulos: [], areas: ['medica'], area: 'medica', clinica: { fuso: 'America/Sao_Paulo' }, usuario: { id: 'nico', profissional_id: null }, convenios: true } as unknown as Eu;
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  sessao.eu = null;
  vi.useRealTimers();
});

it('digita a guia campo por campo: copia na ordem, marca como digitada e abre a próxima', async () => {
  let l = [guia('1'), guia('2')];
  le.mockImplementation(async (c: string) => (c === '/guias/quais' ? { itens: [{ id: 'v1', nome: 'Convênio Exemplo', n: 2, digitadas: 0 }] } : { guias: l, mais: false, tabelas: {} }));
  pede.mockImplementation(async (_: string, c: string, b: { digitada: boolean }) => {
    const g = { ...l.find((x) => c.endsWith(x.id))!, versao: 2, digitada_em: b.digitada ? 'agora' : null };
    l = l.map((x) => (x.id === g.id ? g : x));
    return g;
  });
  abre(Guias, {});
  await mostra('2 guias para digitar');
  botao('Copiar Nº da guia no prestador').click();
  await mostra('1 de 2 copiados');
  botao('Copiar número da carteira').click();
  await mostra('2 de 2 copiados');
  expect(copiado).toEqual(['1', '0001']);
  botao('Digitei, próxima guia').click();
  await mostra('1 guia para digitar');
  expect(pede.mock.calls).toEqual([['PUT', '/guias/1', { versao: 1, digitada: true }]]);
  await mostra('Guia de consulta 2.');
  await mostra('0 de 2 copiados');
  botao('Já digitei esta').click();
  await mostra('Tudo digitado');
  await mostra('Enviei as 2 digitadas');
});

it('o que falta no cadastro é pedido de uma vez, no lugar em que falta, e vale em todas', async () => {
  const c = (n: string, nome: string, onde: 'convenio' | 'servico' | 'profissional', tam: number, x: object = {}) => ({ n, nome, valor: '', tam, onde, falta: true, confira: false, mudou: false, muda: true, ...x });
  const campos = [c('1', 'Registro ANS', 'convenio', 6), c('9', 'Código na operadora', 'convenio', 14), c('16', 'Código CBO', 'profissional', 6, { tabela: 'cbo', sugere: '225120' }), c('20', 'Tabela', 'servico', 2, { tabela: 'procedimento' }), c('21', 'Código do procedimento', 'servico', 10)];
  const vazia = (id: string): Guia => guia(id, { faltam: campos.map((x) => ({ nome: x.nome, onde: x.onde })), secoes: [{ titulo: '', linhas: [campos] }] });
  let l = [vazia('1'), vazia('2')];
  le.mockImplementation(async (x: string) => (x === '/guias/quais' ? { itens: [{ id: 'v1', nome: 'Convênio Exemplo', n: 2, digitadas: 0 }] } : { guias: x.includes('producao') ? l.slice(0, 1) : l, mais: false, tabelas: { cbo: [['225120', 'Médico cardiologista']], procedimento: [['22', 'TUSS, procedimentos'], ['90', 'Tabela própria']] } }));
  pede.mockImplementation(async () => (l = [guia('1'), guia('2')])[0]);
  abre(Guias, {});
  await mostra('Preencha uma vez');
  // Os cinco no mesmo lugar, e nenhum repetido como conserto à parte.
  expect([...document.querySelectorAll('.completa label')].map((x) => x.textContent.trim())).toEqual(['Registro ANS', 'Código na operadora', 'Código CBO', 'Tabela', 'Código do procedimento']);
  expect(document.querySelector('.consertos')).toBeNull();
  expect(texto()).toContain('Médico cardiologista');
  expect(texto()).toContain('Confira');
  const poe = (rotulo: string, v: string): void => escreve(document.getElementById([...document.querySelectorAll<HTMLLabelElement>('.completa label')].find((x) => x.textContent.trim() === rotulo)!.htmlFor) as HTMLInputElement, v);
  poe('Registro ANS', '123456');
  poe('Código do procedimento', '10101012');
  botao('Guardar no cadastro').click();
  await vi.waitFor(() => expect(pede).toHaveBeenCalled());
  // O que ficou em branco não vai.
  expect(pede.mock.calls[0]!.slice(0, 3)).toEqual(['PUT', '/guias/1/cadastro', { registro_ans: '123456', cbo: '225120', tabela: '22', codigo: '10101012' }]);
  await vi.waitFor(() => {
    flushSync();
    expect(document.querySelector('.completa')).toBeNull();
  }, 3_000);
});
it('no papel, o que falta no cadastro também se pede ali', async () => {
  const campo1 = { n: '1', nome: 'Registro ANS', valor: '', tam: 6, onde: 'convenio' as const, falta: true, confira: false, mudou: false, muda: true };
  le.mockResolvedValue({ guias: [guia('1', { faltam: [{ nome: 'Registro ANS', onde: 'convenio' }], secoes: [{ titulo: '', linhas: [[campo1]] }] })], mais: false, tabelas: {} });
  abre(PapelDaGuia as unknown as Component<Record<string, unknown>>, { pedido: 'producao=l1', de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {} });
  await mostra('Preencha uma vez');
  expect(document.querySelectorAll('.completa label')).toHaveLength(1);
  expect(texto()).not.toContain('sai em branco');
});

it('o primeiro convênio: toca no nome, diz o preço e os prazos, e sai pronto', async () => {
  let f = ficha({ id: 'novo', nome: 'Unimed' });
  le.mockImplementation(async (c: string) => (c === '/convenios/opcoes' ? { itens: [] } : f));
  pede.mockImplementation(async (_: string, c: string, b: Record<string, unknown>) => {
    if (c.endsWith('/ficha')) return (f = { ...f, enviar_em: b.enviar_em as number, paga_em: b.paga_em as number, versao: 2 });
    if (c.endsWith('/precos')) return (f = { ...f, servicos: [{ ...f.servicos[0]!, preco: 12_000 }] });
    return { id: 'novo', nome: b.nome, ativo: true, versao: 1 };
  });
  const prontos: Pronto[] = [];
  abre(Comeca, { onpronto: (r: Pronto) => prontos.push(r), onsegue: () => {} });
  await mostra('Só atendo particular');
  botao('Unimed').click();
  await mostra('Pagam pela consulta');
  escreve(document.querySelector<HTMLInputElement>('[data-dele] input')!, '120');
  escreve(campo('Enviar a guia'), '30');
  escreve(campo('Eles pagam'), '9999');
  const salva = (tela as { salva: () => Promise<boolean> }).salva;
  expect(await salva()).toBe(false);
  await mostra('vai de 1 a 730 dias');
  expect(pede).not.toHaveBeenCalled();
  escreve(campo('Eles pagam'), '45');
  expect(await salva()).toBe(true);
  expect(pede.mock.calls.map((c) => [c[0], (c[1] as string).replace(/convenios\/(?!novo)[^/]+/, 'convenios/x')])).toEqual([['PUT', '/convenios/x'], ['PUT', '/convenios/novo/ficha'], ['POST', '/convenios/novo/precos']]);
  expect(prontos).toEqual([{ convenios: [{ id: 'novo', nome: 'Unimed', preco: 12_000, enviar_em: 30, paga_em: 45 }], particular: false }]);
  // De novo, sem nada mudado: não grava outra vez.
  expect(await salva()).toBe(true);
  expect(pede).toHaveBeenCalledTimes(3);
});

it('o imposto retido aparece na conta e vai à parte, sem baixar o que o convênio reconheceu', async () => {
  le.mockImplementation(async () => ficha({ retencoes: [{ nome: 'IRRF', por: 150 }, { nome: 'PIS, Cofins e CSLL', por: 465 }] }));
  pede.mockResolvedValue({ a_menos: 0 });
  abre(PopLote as unknown as Component<Record<string, unknown>>, { faz: 'receber', itens: [{ id: 'l1', dia: '2026-12-21', paciente: { id: 'p', nome: 'Pessoa' }, servico: 'Consulta', valor: 21_000, sem_senha: false, papel: null }], l: { id: 'v1', nome: 'Convênio Exemplo' }, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {}, onpronto: () => {} });
  await mostra('Cai na conta');
  expect(texto().replace(/\u00a0/g, ' ')).toContain('Cai na contaR$ 197,08');
  document.querySelector<HTMLButtonElement>('form button.todo')!.click();
  await vi.waitFor(() => expect(pede).toHaveBeenCalled());
  expect(pede.mock.calls[0]![2]).toMatchObject({ linhas: [{ id: 'l1', pago: 21_000 }], retidos: [{ nome: 'IRRF', valor: 315 }, { nome: 'PIS, Cofins e CSLL', valor: 977 }] });
});

it('no dia 1º as regras não repetem o mesmo dia, e sair com mudança pergunta', async () => {
  vi.useFakeTimers({ now: new Date('2027-01-01T15:00:00Z'), toFake: ['Date'] });
  // O dia da tela vem do relógio da sessão, que começou antes do de mentira.
  sessao.agora = Date.now();
  rota.vai('/convenios/v1/regras', true);
  abre(Regras as unknown as Component<Record<string, unknown>>, { f: ficha(), onmudou: () => {}, onvelha: () => {}, sujo: false });
  await mostra('Consulta');
  escreve(document.querySelector<HTMLInputElement>('input[aria-label="Quanto Convênio Exemplo paga por Consulta"], .quanto input')!, '150');
  await mostra('O preço vale a partir de');
  const dias = [...document.querySelectorAll('.barra [role=radio]')].map((b) => b.textContent.trim());
  expect(dias).toEqual(['Hoje', 'Outro dia']);
  rota.vai('/hoje');
  await mostra('Guardar antes de sair?');
  expect(rota.caminho).toBe('/convenios/v1/regras');
  botao('Sair sem guardar').click();
  await vi.waitFor(() => expect(rota.caminho).toBe('/hoje'));
});

it('convênio sem valor combinado: pergunta uma vez, guarda sem ele, e nunca usa o preço do particular calado', async () => {
  let f = ficha({ id: 'novo', nome: 'Unimed' });
  le.mockImplementation(async (c: string) => (c === '/convenios/opcoes' ? { itens: [] } : f));
  pede.mockImplementation(async (_: string, c: string, b: Record<string, unknown>) => (c.endsWith('/precos') ? (f = { ...f, servicos: [{ ...f.servicos[0]!, preco: (b.itens as { preco: number | null }[])[0]!.preco, desde: '2026-12-21' }] }) : { id: 'novo', nome: b.nome, ativo: true, versao: 1 }));
  abre(Comeca, { onsegue: () => {} });
  await mostra('Só atendo particular');
  botao('Unimed').click();
  await mostra('Pagam pela consulta');
  expect(document.querySelector<HTMLInputElement>('[data-dele] input')!.placeholder).toBe('não sei');
  const salva = (tela as { salva: () => Promise<boolean> }).salva;
  expect(await salva()).toBe(false);
  await mostra('Falta quanto Unimed paga pela consulta');
  expect(pede).not.toHaveBeenCalled();
  expect(await salva(), 'já perguntou: guarda sem o valor').toBe(true);
  expect(pede.mock.calls.some((c) => String(c[1]).endsWith('/precos')), 'sem valor já é falta: nada a gravar').toBe(false);
  // A clínica diz que paga o mesmo: fica dito, com o preço vazio a partir de hoje.
  document.querySelector<HTMLInputElement>('[data-dele] input[type=checkbox]')!.click();
  flushSync();
  expect(await salva()).toBe(true);
  expect(pede.mock.calls.at(-1)![2]).toMatchObject({ itens: [{ procedimento_id: 's1', preco: null }] });
});

it('serviço sem valor é falta em qualquer convênio, e quem disse que paga igual continua igual', () => {
  expect(faltaValor({ preco: null, desde: null }), 'ninguém disse nada').toBe(true);
  expect(faltaValor({ preco: 0, desde: '2026-12-21' })).toBe(true);
  expect(faltaValor({ preco: null, desde: '2026-12-21' }), 'paga o da tabela da clínica').toBe(false);
  expect(faltaValor({ preco: 12_000, desde: '2026-12-21' })).toBe(false);
  expect([combinado(0), combinado(12_000)]).toEqual(['falta o valor', reais(12_000)]);
});

it('as regras escrevem falta, e não o preço do particular, no convênio sem nenhum valor', async () => {
  abre(Regras, { f: ficha(), pode: true, sujo: false, onmudou: () => {}, onvelha: () => {} });
  await mostra('a guia avisa que falta o valor');
  expect(document.querySelector<HTMLInputElement>('.quanto input')!.placeholder).toBe('falta');
});

it('o que voltou de uma recusa também vem com imposto retido', async () => {
  le.mockImplementation(async (r: string) => (r.startsWith('/convenios/') ? ficha({ retencoes: [{ nome: 'IRRF', por: 150 }] }) : { itens: [], cursor: null }));
  pede.mockResolvedValue({});
  const g = { id: 'g1', convenio: { id: 'v1', nome: 'Convênio Exemplo' }, paciente: { id: 'p', nome: 'Pessoa' }, servico: 'Consulta', codigo: null, profissional: 'Dra. Marina', dia: '2026-12-01', senha: null, protocolo: null, enviada_em: null, motivo: 'pagou_menos', texto: null, valor: 10_000, soube_em: '2026-12-10', contesta_ate: null, faltam: null, situacao: 'aberta', recurso: null, recorreu_em: null, responde_ate: null, respondida_em: null, recuperado: 0, vezes: 1, vezes_voltou: 0, versao: 2 };
  abre(PopGlosa as unknown as Component<Record<string, unknown>>, { g, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {}, onmudou: () => {} });
  await mostra('O dinheiro voltou');
  botao('O dinheiro voltou').click();
  await mostra('Cai na conta');
  expect(texto().replace(/\u00a0/g, ' ')).toContain('Cai na contaR$ 98,50');
  botao('Pôr no caixa').click();
  await vi.waitFor(() => expect(pede).toHaveBeenCalled());
  expect(pede.mock.calls[0]![2]).toMatchObject({ acao: 'recuperar', valor: 10_000, retidos: [{ nome: 'IRRF', valor: 150 }] });
});
