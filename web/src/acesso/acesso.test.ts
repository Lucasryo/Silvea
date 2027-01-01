import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it, test, vi } from 'vitest';
import type { Registro } from '../gestao/tipos';
import { detalhes, escolhas, frase, linhas, olhar, sobreO, sujeito, tipo } from './historico';
import { alertas, aMais, conta, DO_CARGO, efetivas, estado, extrasFicam, noCargo, PERMS, podeDar, podeDeixar, senhaNova, vira, type Acesso, type QuemDa } from './permissoes';
import { faltaNaSenha } from './senha';

vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { tem: () => true } }));
const bia: Acesso = { cargo: 'Recepcao', mais: [], menos: [] };
test('liga e desliga sempre em relação ao cargo', () => {
  const a = vira(bia, 'VerFinanceiro');
  expect([estado(a, 'VerFinanceiro'), a.mais]).toEqual(['mais', ['VerFinanceiro']]);
  expect(vira(a, 'VerFinanceiro')).toEqual(bia);
  const b = vira(bia, 'EditarAgenda');
  expect([estado(b, 'EditarAgenda'), efetivas(b).includes('EditarAgenda')]).toEqual(['menos', false]);
  // No cargo novo o que era a mais já é do cargo.
  expect(noCargo(vira(a, 'EditarAgenda'), 'Financeiro')).toEqual({ cargo: 'Financeiro', mais: [], menos: [] });
});
test('a lista é a mesma do servidor', () => {
  const rs = readFileSync(new URL('../../../servidor/crates/nucleo/src/permissao.rs', import.meta.url), 'utf8');
  const cargo = (n: string): string[] => [...rs.slice(rs.indexOf(`Self::${n} => Permissoes::de(`)).split(']')[0]!.matchAll(/P::(\w+)/g)].map((m) => m[1]!).sort();
  for (const c of ['Recepcao', 'Profissional', 'Enfermagem', 'Financeiro', 'Gerencia'] as const) expect([...DO_CARGO[c]].sort()).toEqual(cargo(c));
  const todas = [...rs.slice(rs.indexOf('permissoes! {')).split('}')[0]!.matchAll(/(\w+) = \d+/g)].map((m) => m[1]!).sort();
  expect(PERMS.map((p) => p.id).sort()).toEqual(todas);
});
it('fora da gerência, ninguém dá o que não tem, nem a chave da casa', () => {
  const chefe: QuemDa = { cargo: 'Recepcao', tem: [...DO_CARGO.Recepcao, 'GerenciarUsuarios'] };
  const novo = (cargo: Acesso['cargo']): Acesso => ({ cargo, mais: [], menos: [] });
  const cargos = Object.keys(DO_CARGO) as Acesso['cargo'][];
  expect(cargos.filter((c) => podeDeixar(chefe, novo(c), null))).toEqual(['Recepcao']);
  expect(cargos.filter((c) => podeDeixar({ cargo: 'Gerencia', tem: [] }, novo(c), null))).toEqual(cargos);
  expect([podeDar(chefe, 'EditarAgenda'), podeDar(chefe, 'VerProntuario'), podeDar(chefe, 'GerenciarUsuarios')]).toEqual([true, false, false]);
  // Tirar pode, e o que a pessoa já tinha não conta como ganho.
  const medica = novo('Profissional');
  expect(podeDeixar(chefe, vira(medica, 'Prescrever'), medica)).toBe(true);
  expect(podeDeixar(chefe, medica, vira(medica, 'Prescrever'))).toBe(false);
});
it('a tela só oferece a permissão que o servidor usa, e a que passar a valer volta para a lista', () => {
  const crates = new URL('../../../servidor/crates/', import.meta.url);
  const rs = readdirSync(crates).flatMap((c) => {
    const src = new URL(`${c}/src/`, crates);
    return existsSync(src) ? (readdirSync(src, { recursive: true }) as string[]).filter((f) => f.endsWith('.rs') && !f.endsWith('permissao.rs')).map((f) => readFileSync(new URL(f.replaceAll('\\', '/'), src), 'utf8')) : [];
  }).join('\n');
  expect(PERMS.filter((p) => !new RegExp(`\\b${p.id}\\b`).test(rs)).map((p) => p.id)).toEqual(PERMS.filter((p) => p.espera).map((p) => p.id));
  // Quem já recebeu continua com ela: trocar outra coisa não a tira, e a conta da tela não a mostra.
  const a: Acesso = { cargo: 'Recepcao', mais: ['AnonimizarDados'], menos: [] };
  expect([vira(a, 'VerFinanceiro').mais, conta(a.mais)]).toEqual([['AnonimizarDados', 'VerFinanceiro'], 0]);
});
test('avisa do que pede um segundo olhar', () => {
  expect(alertas(bia)).toEqual([]);
  expect(alertas(vira(vira(bia, 'EditarFinanceiro'), 'VerProntuario')).map((a) => a.id)).toEqual(['saude', 'caixa']);
});
test('a senha inicial dá para ditar', () => {
  expect(senhaNova(() => 0)).toBe('lago-lago-lago-100');
  expect(senhaNova()).toMatch(/^[a-z]+-[a-z]+-[a-z]+-\d{3}$/);
});
test('o registro vira frase', () => {
  expect(frase({ acao: 'leu_prontuario', alvo: 'paciente' })).toBe('abriu o prontuário');
  expect([sujeito({ acao: 'paciente_assinou', usuario: null }), frase({ acao: 'paciente_assinou', alvo: 'documento' })]).toEqual(['O paciente', 'assinou pelo celular']);
  expect(frase({ acao: 'mudou', alvo: 'regra' })).toBe('mudou uma regra');
  expect(frase({ acao: 'criou', alvo: 'regra', detalhe: { quando: 'faltou', passos: [{ fazer: 'mensagem' }] } })).toBe('criou uma rotina');
  expect(frase({ acao: 'fez_algo_novo', alvo: 'x' })).toBe('fez algo novo');
  expect([tipo({ acao: 'entrou', alvo: 'usuario' }), tipo({ acao: 'leu_prontuario', alvo: 'paciente' }), tipo({ acao: 'mudou', alvo: 'compromisso' })]).toEqual(['acesso', 'saude', 'agenda']);
  expect(olhar({ acao: 'entrou', alvo: 'usuario', detalhe: null }, 180)).toBe('Fora do horário');
  expect(olhar({ acao: 'entrou', alvo: 'usuario', detalhe: null }, 600)).toBeNull();
  // Horário desmarcado por outro sistema não é papel assinado que caiu.
  expect(olhar({ acao: 'cancelou_pela_ligacao', alvo: 'compromisso', detalhe: null }, 600)).toBeNull();
  expect(detalhes({ aparelho: 'Chrome', paciente_id: 'x', aceita: true, para: { tipo: 'pix' } })).toEqual([{ nome: 'Aparelho', valor: 'Chrome' }, { nome: 'Aceitou', valor: 'sim' }, { nome: 'Para', valor: 'tipo Pix' }]);
  expect(frase({ acao: 'desfez', alvo: 'modulo', detalhe: { acao: 'mudou_modulo' } })).toBe('desfez: mudou um recurso');
  expect(frase({ acao: 'confirmou', alvo: 'caixa' })).toBe('confirmou um pagamento');
});
test('dinheiro, data e nome de acesso saem escritos como gente lê', () => {
  const t = (d: Record<string, unknown>, mudanca?: string): string => detalhes(d, { fuso: 'America/Sao_Paulo', mudanca }).map((x) => `${x.nome}: ${x.valor}`).join(' | ').replaceAll('\u00a0', ' ');
  expect(t({ valor: 10050, enviada_em: '2026-12-21', mes: '2026-12-01', em: '2026-12-21T13:20:00Z' })).toBe('Valor: R$ 100,50 | Enviada em: 21/12/2026 | Mês: 12/2026 | Em: 21/12/2026 às 10:20');
  expect(t({ mais: ['EditarAgenda'], menos: [], tipo: 'entrada', pedido: 'a', acao: 'mudou' })).toBe('Acessos a mais: Marcar e remarcar | Tipo: entrada');
  expect(t({ de: 'ligado', para: 'desligado', modulo: 'recados', motivo: 'Teste' }, 'Recados: ligado para desligado')).toBe('Motivo: Teste');
});
test('trocar de cargo diz o que a pessoa tem a mais e continua no cargo novo', () => {
  const antes = { cargo: 'Gerencia' as const, mais: ['VerProntuario'], menos: [] };
  expect(aMais(antes)).toHaveLength(1);
  expect(extrasFicam({ cargo: 'Recepcao', mais: ['VerProntuario'], menos: [] }, antes)).toBe(true);
  expect(extrasFicam({ cargo: 'Recepcao', mais: [], menos: [] }, antes)).toBe(false);
});

test('entradas seguidas viram uma linha com os nomes, e o resto continua à vista', () => {
  const r = (acao: string, nome: string): Registro => ({ id: `${acao}${nome}`, quando: '2026-12-21T12:00:00Z', acao, alvo: 'usuario', alvo_id: null, detalhe: {}, usuario: { id: nome, nome } }) as unknown as Registro;
  const l = linhas([r('entrou', 'Bia'), r('entrou', 'Paula'), r('entrou', 'Bia'), r('saiu', 'Bia'), r('entrou', 'Nico')], () => 'd');
  expect(l.map((x) => [x.quem, x.n])).toEqual([['Bia e Paula', 3], ['Bia', 1], ['Nico', 1]]);
});

describe('senha própria', () => {
  it('diz o que falta, uma coisa por vez', () => {
    expect(faltaNaSenha('', 'x', 'a@b.c')).toMatch(/^Mais 10 letras/);
    expect(faltaNaSenha('nove-letr', 'x', 'a@b.c')).toMatch(/^Mais 1 letra\./);
    expect(faltaNaSenha('ponte-vela-123', 'ponte-vela-123', 'a@b.c')).toBe('É a mesma de agora.');
    expect(faltaNaSenha('aaaaaaaaaaaa', 'x', 'a@b.c')).toMatch(/^Fácil/);
    expect(faltaNaSenha('BIA@lumiar.exemplo', 'x', 'bia@lumiar.exemplo')).toMatch(/^Fácil/);
    expect(faltaNaSenha('café com pão', 'x', 'a@b.c')).toBe('');
  });
});
describe('histórico com nome', () => {
  const pessoa = (nome: string): { id: string; nome: string } => ({ id: nome, nome });
  it('prefere o paciente, depois a coisa, e não repete quem fez', () => {
    expect(sobreO({ usuario: pessoa('Bia'), alvo_nome: 'Consulta', paciente: pessoa('Nair') })).toBe('Nair');
    expect(sobreO({ usuario: pessoa('Bia'), alvo_nome: 'Consulta', paciente: null })).toBe('Consulta');
    expect(sobreO({ usuario: pessoa('Bia'), alvo_nome: 'Bia', paciente: null })).toBe('');
    expect(sobreO({ usuario: null, alvo_nome: null, paciente: null })).toBe('');
  });
  it('escreve cada ação para escolher', () => {
    expect(escolhas(['mudou', 'entrou', 'acao_nova'])).toEqual([
      { id: 'acao_nova', texto: 'Quem acao nova' },
      { id: 'entrou', texto: 'Quem entrou no sistema' },
      { id: 'mudou', texto: 'Quem mudou qualquer coisa' },
    ]);
  });
});

describe('toda ação que o servidor registra tem frase de gente', () => {
  const raiz = new URL('../../../servidor/crates/', import.meta.url);
  const rs = readdirSync(raiz, { recursive: true, encoding: 'utf8' }).filter((f) => f.includes('/src/') && f.endsWith('.rs')).map((f) => readFileSync(new URL(f, raiz), 'utf8')).join('\n');
  const acoes = [...rs.matchAll(/Acao::nova\(\s*"([a-z_]+)",\s*"([a-z_]+)"/g)].map((m) => ({ alvo: m[1]!, acao: m[2]! }));
  // O que não se desfaz fica fora da tabela, mas também vai para o histórico.
  for (const m of rs.matchAll(/registra\([^;]*?"([a-z_]+)",\s*\("([a-z_]+)",/g)) if (!acoes.some((a) => a.alvo === m[2] && a.acao === m[1])) acoes.push({ alvo: m[2]!, acao: m[1]! });
  it('acha o registro do servidor', () => expect(acoes.length).toBeGreaterThan(100));
  // Verbo solto, sem dizer a coisa, é sinal de que a frase saiu do nome interno.
  it.each(acoes.map((a) => [`${a.alvo}.${a.acao}`, a] as const))('%s', (_, a) => {
    const f = frase(a);
    expect(f).toMatch(/ /);
    expect(f).not.toMatch(/_|\b(lancou|comecou|convenio|servico|medico)\b/);
  });
});
test('a baixa que o banco fez diz que foi ele', () => {
  expect(sujeito({ acao: 'confirmou', usuario: null, detalhe: { por: 'banco' } })).toBe('O banco');
  expect(sujeito({ acao: 'confirmou', usuario: null })).toBe('O sistema');
});
