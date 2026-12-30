// Servidor de mentira para desenvolver e testar as telas sem banco. Segue docs/API.md e só tem gente inventada.
// Fora do pacote final. Rode: npm run falso (PORTA, padrão 8080). Entrega também o que houver em dist/.
import { createServer } from 'node:http';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { randomUUID, createHash } from 'node:crypto';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as assinatura from './assinatura.mjs';
import { painel } from './painel.mjs';

const PORTA = Number(process.env.PORTA ?? 8080);
const DIST = fileURLToPath(new URL('../dist', import.meta.url));
const FUSO = 'America/Sao_Paulo';
const id = (t) => {
  const h = createHash('md5').update(t).digest('hex');
  return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
};
const sem = (t) => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
// SILVEA_AGORA=2026-12-21T10:20:00-03:00 faz o relógio começar no dia de exemplo.
const DESVIO = process.env.SILVEA_AGORA ? Date.parse(process.env.SILVEA_AGORA) - Date.now() : 0;
const hojeSP = () => new Intl.DateTimeFormat('en-CA', { timeZone: FUSO }).format(new Date(Date.now() + DESVIO));
const soma = (d, n) => new Date(Date.parse(`${d}T12:00:00Z`) + n * 864e5).toISOString().slice(0, 10);
const em = (dia, hm) => new Date(`${dia}T${hm}:00-03:00`).toISOString().replace('.000Z', 'Z');
const agora = () => new Date(Date.now() + DESVIO).toISOString().replace(/\.\d+Z$/, 'Z');

const PADRAO = {
  Recepcao: ['VerAgenda', 'EditarAgenda', 'MovimentarFila', 'VerFichaPaciente', 'EditarPaciente'],
  Profissional: ['VerAgenda', 'MovimentarFila', 'VerFichaPaciente', 'VerProntuario', 'EditarProntuario', 'Prescrever'],
  Enfermagem: ['VerAgenda', 'MovimentarFila', 'VerFichaPaciente', 'VerProntuario'],
  Financeiro: ['VerAgenda', 'VerFichaPaciente'],
  Gerencia: ['VerAgenda', 'EditarAgenda', 'MovimentarFila', 'VerFichaPaciente', 'EditarPaciente', 'GerenciarUsuarios', 'ConfigurarModulos'],
};
const MEDS = [
  ['Paracetamol 500 mg', 'comprimido', 'simples', 'paracetamol'], ['Losartana 50 mg', 'comprimido', 'simples', 'losartana'], ['Vitamina D 1.000 UI', 'cápsula', 'simples', 'colecalciferol'],
  ['Loratadina 10 mg', 'comprimido', 'simples', 'loratadina'], ['Omeprazol 20 mg', 'cápsula', 'simples', 'omeprazol'], ['Ibuprofeno 400 mg', 'comprimido', 'simples', 'ibuprofeno'], ['Dipirona 500 mg', 'comprimido', 'simples', 'dipirona'],
  ['Amoxicilina 500 mg', 'cápsula', 'antibiotico', 'penicilina'], ['Azitromicina 500 mg', 'comprimido', 'antibiotico', 'azitromicina'], ['Doxiciclina 100 mg', 'comprimido', 'antibiotico', 'doxiciclina'],
  ['Sertralina 50 mg', 'comprimido', 'controlado', 'sertralina'], ['Amitriptilina 25 mg', 'comprimido', 'controlado', 'amitriptilina'],
].map(([nome, unidade, tipo, sub]) => ({ id: id(`med/${nome}`), nome, unidade, tipo, sub }));

// Lê o catálogo de módulos direto do servidor de verdade, para não ter duas listas.
function catalogo() {
  const f = fileURLToPath(new URL('../../servidor/crates/nucleo/src/modulos.rs', import.meta.url));
  if (!existsSync(f)) return [];
  const P = { Fixo: 'fixo', Ligado: 'ligado', Teste: 'teste', Desligado: 'desligado', EmBreve: 'em_breve' };
  return [...readFileSync(f, 'utf8').matchAll(/m\("(\w+)", "(\w+)", "([^"]+)", "([^"]+)", (\w+), (?:None|Some\("(\w+)"\))\)/g)].map((m) => ({
    grupo: m[1], id: m[2], nome: m[3], texto: m[4], padrao: P[m[5]], depende: m[6] ?? null,
    estado: { Fixo: 'ligado', Ligado: 'ligado', Teste: 'teste' }[m[5]] ?? 'desligado', cargos: [], usuarios: [], porcentagem: 100, versao: 0,
  }));
}
const LOGO = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><circle cx="20" cy="20" r="20" fill="#0F6478"/><path d="M9 24a11 11 0 0 1 22 0z" fill="#fff"/><path d="M12 28.5h16M16 32.5h8" stroke="#fff" stroke-width="2" stroke-linecap="round"/></svg>')}`;

function clinica(slug, nome, cor, suave, logo) {
  return {
    dados: { id: id(slug), slug, nome, cor, suave, logo, fuso: FUSO },
    usuarios: [], profs: [], salas: [], tipos: [], pacientes: new Map(), comps: new Map(), bloqueios: new Map(), espera: new Map(),
    alergias: new Map(), atends: new Map(), receitas: new Map(), frases: [], modulos: catalogo(), telas: new Set(),
  };
}
function semeia() {
  const l = clinica('lumiar', 'Lumiar', '#0F6478', '#E7F1F3', LOGO);
  const u = (c, k, nome, email, cargo) => c.usuarios.push({ id: id(`${c.dados.slug}/${k}`), nome, email, cargo, senha: 'silvea-exemplo', pin: '2468' });
  u(l, 'marina', 'Dra. Marina Falcão', 'marina@lumiar.exemplo', 'Profissional');
  u(l, 'davi', 'Dr. Davi Arantes', 'davi@lumiar.exemplo', 'Profissional');
  u(l, 'paula', 'Enf. Paula Reis', 'paula@lumiar.exemplo', 'Enfermagem');
  u(l, 'bia', 'Bia Moura', 'bia@lumiar.exemplo', 'Recepcao');
  u(l, 'nico', 'Nico Tavares', 'nico@lumiar.exemplo', 'Financeiro');
  u(l, 'sofia', 'Sofia Lins', 'sofia@lumiar.exemplo', 'Gerencia');
  l.salas = [['c1', 'Consultório 1'], ['c2', 'Consultório 2'], ['pr', 'Sala de procedimentos']].map(([k, nome]) => ({ id: id(`lumiar/${k}`), nome }));
  l.tipos = [['Consulta', 45], ['Retorno', 30], ['Exame', 30], ['Procedimento', 60]].map(([nome, d]) => ({ id: id(`lumiar/${nome}`), nome, duracao_min: d }));
  const T = Object.fromEntries(l.tipos.map((t) => [t.nome, t]));
  const exp = [1, 2, 3, 4, 5].flatMap((dia) => [{ dia, de_min: 480, ate_min: 720 }, { dia, de_min: 840, ate_min: 1080 }]);
  l.profs = [['marina', 'Dra. Marina Falcão', 'Dra. Marina', 'c1', ['Consulta', 'Retorno', 'Exame'], 'CRM 123456 SP'], ['davi', 'Dr. Davi Arantes', 'Dr. Davi', 'c2', ['Consulta', 'Retorno', 'Procedimento'], 'CRM 654321 SP'], ['paula', 'Enf. Paula Reis', 'Enf. Paula', 'pr', ['Procedimento', 'Exame'], 'COREN 112233 SP']].map(
    ([k, nome, curto, s, ts, conselho]) => ({ id: id(`lumiar/prof/${k}`), nome, curto, conselho, sala_id: id(`lumiar/${s}`), usuario_id: id(`lumiar/${k}`), tipos: ts.map((t) => ({ id: T[t].id, duracao_min: T[t].duracao_min })), expediente: exp }),
  );
  const paciente = (c, nome, i) => c.pacientes.set(id(`${c.dados.slug}/pac/${nome}`), {
    id: id(`${c.dados.slug}/pac/${nome}`), nome, nome_social: null, nascimento: nome === 'Nair Coelho' ? '1968-05-14' : `${1950 + ((i * 7) % 55)}-0${1 + (i % 9)}-1${i % 9}`,
    telefone: `(11) 90000-00${String(i).padStart(2, '0')}`, convenio: i % 5 ? 'Convênio Exemplo' : null, convenio_validade: i % 5 ? soma(hojeSP(), nome === 'Joana Tavares' ? -21 : 200) : null, cpf: null, email: null, versao: 1,
  });
  ['Rosa Amaral', 'Lívia Monteiro', 'Caio Bastos', 'Nair Coelho', 'Bruno Lacerda', 'Selma Duarte', 'Artur Lins', 'Joana Tavares', 'Pedro Vidal', 'Ângela Moura', 'Igor Matos', 'Rui Sampaio', 'Helena Prado', 'Otávio Senna', 'Teresa Nunes', 'Marta Queiroz', 'Dalva Pires', 'Odete Ramos'].forEach((n, i) => paciente(l, n, i + 1));
  const hoje = hojeSP();
  const poe = (k, d, p, s, de, ate, n, t, st, encaixe = false) => {
    const dia = soma(hoje, d);
    const cid = id(`lumiar/comp/${k}`);
    l.comps.set(cid, {
      id: cid, paciente: { id: id(`lumiar/pac/${n}`), nome: n }, profissional_id: id(`lumiar/prof/${p}`), sala_id: s ? id(`lumiar/${s}`) : null, tipo_id: T[t].id, inicio: em(dia, de), fim: em(dia, ate),
      situacao: st, encaixe, nota: null, chegou_em: ['chegou', 'atendimento', 'finalizado'].includes(st) ? new Date(Math.min(Date.parse(em(dia, de)), Date.now() + DESVIO) - 48e4).toISOString() : null,
      comecou_em: ['atendimento', 'finalizado'].includes(st) ? em(dia, de) : null, terminou_em: st === 'finalizado' ? em(dia, ate) : null, versao: 1,
    });
  };
  [
    ['a1', 0, 'marina', 'c1', '08:15', '09:00', 'Rosa Amaral', 'Consulta', 'finalizado'], ['a2', 0, 'marina', 'c1', '09:00', '09:45', 'Lívia Monteiro', 'Consulta', 'finalizado'], ['a3', 0, 'marina', 'c1', '09:45', '10:14', 'Caio Bastos', 'Retorno', 'finalizado', true],
    ['a4', 0, 'marina', 'c1', '10:15', '11:00', 'Nair Coelho', 'Consulta', 'atendimento'], ['a5', 0, 'marina', 'c1', '11:00', '11:45', 'Bruno Lacerda', 'Consulta', 'chegou'], ['a6', 0, 'marina', 'c1', '14:00', '14:45', 'Selma Duarte', 'Retorno', 'confirmado'], ['a7', 0, 'marina', null, '14:45', '15:30', 'Artur Lins', 'Retorno', 'confirmado'],
    ['b1', 0, 'davi', 'c2', '08:30', '09:15', 'Joana Tavares', 'Consulta', 'finalizado'], ['b2', 0, 'davi', 'c2', '10:00', '10:45', 'Pedro Vidal', 'Consulta', 'atendimento'], ['b3', 0, 'davi', 'c2', '11:15', '12:00', 'Ângela Moura', 'Retorno', 'confirmado'], ['b4', 0, 'davi', 'pr', '14:15', '15:00', 'Igor Matos', 'Procedimento', 'confirmado'],
    ['c1', 0, 'paula', 'pr', '08:00', '08:45', 'Rui Sampaio', 'Procedimento', 'finalizado'], ['c2', 0, 'paula', 'pr', '09:30', '10:00', 'Helena Prado', 'Exame', 'finalizado'], ['c3', 0, 'paula', 'pr', '10:00', '10:30', 'Otávio Senna', 'Exame', 'atendimento'], ['c4', 0, 'paula', 'pr', '11:00', '12:00', 'Teresa Nunes', 'Procedimento', 'marcado'], ['c5', 0, 'paula', 'pr', '15:00', '15:30', 'Nair Coelho', 'Exame', 'confirmado'],
    ['t1', 1, 'marina', 'c1', '08:30', '09:00', 'Rui Sampaio', 'Retorno', 'confirmado'], ['t2', 1, 'marina', 'c1', '10:00', '10:45', 'Ângela Moura', 'Consulta', 'marcado'], ['t3', 1, 'marina', 'c1', '14:00', '14:45', 'Joana Tavares', 'Consulta', 'confirmado'], ['t4', 1, 'davi', 'c2', '09:45', '10:30', 'Pedro Vidal', 'Retorno', 'confirmado'],
    ['u1', 2, 'marina', 'c1', '09:00', '09:45', 'Selma Duarte', 'Consulta', 'confirmado'], ['u2', 2, 'marina', 'c1', '09:45', '10:15', 'Otávio Senna', 'Retorno', 'confirmado', true], ['u3', 2, 'marina', 'c1', '15:00', '15:45', 'Teresa Nunes', 'Consulta', 'marcado'], ['w1', 3, 'marina', 'c1', '08:30', '09:15', 'Caio Bastos', 'Consulta', 'confirmado'], ['w2', 3, 'marina', 'c1', '10:30', '11:15', 'Artur Lins', 'Consulta', 'marcado'],
  ].forEach((x) => poe(...x));
  [['1', 'Dalva Pires', 'marina', 'Consulta', 'De manhã', 7], ['2', 'Odete Ramos', null, 'Retorno', 'Qualquer dia depois das 15h', 3]].forEach(([k, n, p, t, preferencia, d]) =>
    l.espera.set(id(`esp${k}`), { id: id(`esp${k}`), paciente: { id: id(`lumiar/pac/${n}`), nome: n }, profissional_id: p && id(`lumiar/prof/${p}`), tipo_id: T[t].id, preferencia, criado_em: em(soma(hoje, -d), '09:00'), versao: 1 }));
  const nair = id('lumiar/pac/Nair Coelho');
  l.alergias.set(nair, [{ id: id('al1'), substancia: 'Penicilina', reacao: 'Placas no corpo', gravidade: 'grave' }]);
  const item = (nome, instrucao, dose, vezes, dias) => { const m = MEDS.find((x) => x.nome === nome); return { medicamento_id: m.id, nome, unidade: m.unidade, tipo: m.tipo, dose, vezes, se_precisar: false, dias: null, continuo: true, instrucao, quantidade: dose * vezes * dias }; };
  const eu = l.usuarios[0];
  const antiga = id('atend-antigo');
  l.atends.set(antiga, { id: antiga, situacao: 'encerrado', paciente_id: nair, profissional_id: l.profs[0].id, compromisso_id: null, texto: 'Queixa\nDor lombar depois de carregar peso.\n\nExame\nMarcha preservada. Dor à palpação lombar.\n\nConduta\nCaminhar todos os dias.\nRetorno em 14 dias.\n\nOrientações\nEvitar carregar peso.', marcas: [{ id: id('mk'), regiao: 'lombar', lado: 'direito', tipo: 'Aperta', forca: 5, desde: null, nota: null }], exame: {}, comecou_em: em(soma(hoje, -14), '09:00'), encerrado_em: em(soma(hoje, -14), '09:40'), adendos: [], versao: 4 });
  const ra = id('rec-antiga');
  l.receitas.set(ra, { id: ra, paciente_id: nair, profissional_id: l.profs[0].id, atendimento_id: antiga, situacao: 'assinada', itens: [item('Losartana 50 mg', '1 comprimido uma vez por dia, uso contínuo', 1, 1, 30), item('Vitamina D 1.000 UI', '1 cápsula uma vez por dia, uso contínuo', 1, 1, 30)], assinada_em: em(soma(hoje, -14), '09:41'), resumo_hash: 'a'.repeat(64), cancelada_motivo: null, versao: 2, criada_em: em(soma(hoje, -14), '09:41') });
  const atual = id('atend-hoje');
  l.atends.set(atual, { id: atual, situacao: 'aberto', paciente_id: nair, profissional_id: l.profs[0].id, compromisso_id: id('lumiar/comp/a4'), texto: 'Queixa\nDor lombar voltou há três semanas, mais do lado direito. Piora sentada.\n\nExame\nMarcha preservada. Palpação lombar: ___\n\nConduta\nRenovo losartana 50 mg, 1 comprimido uma vez por dia, uso contínuo.\nRetorno em 30 dias.\n\nOrientações\n', marcas: [{ id: id('m1'), regiao: 'lombar', lado: 'direito', tipo: 'Aperta', forca: 6, desde: 'há 3 semanas', nota: null }, { id: id('m2'), regiao: 'ombro', lado: 'direito', tipo: 'Pontada', forca: 2, desde: 'desde agosto', nota: null }], exame: { estomago: { e: 'olho', t: ['Azia'] } }, comecou_em: agora(), encerrado_em: null, adendos: [], versao: 1 });
  l.frases = [{ atalho: 'retorno', texto: 'Retorno em ___ dias, antes se piorar.', dono: null }, { atalho: 'sem-queixa', texto: 'Sem queixas hoje.', dono: null }];
  void eu;
  const a = clinica('aroeira', 'Aroeira Odontologia', '#566218', '#F0F2E4', null);
  u(a, 'taina', 'Dra. Tainá Rocha', 'taina@aroeira.exemplo', 'Profissional');
  u(a, 'gerente', 'Gerência Aroeira', 'gerencia@aroeira.exemplo', 'Gerencia');
  a.salas = [{ id: id('aroeira/cadeira'), nome: 'Cadeira 1' }];
  a.tipos = [{ id: id('aroeira/Avaliação'), nome: 'Avaliação', duracao_min: 40 }];
  a.profs = [{ id: id('aroeira/prof/taina'), nome: 'Dra. Tainá Rocha', curto: 'Dra. Tainá', conselho: 'CRO 98765 SP', sala_id: a.salas[0].id, usuario_id: id('aroeira/taina'), tipos: [{ id: a.tipos[0].id, duracao_min: 40 }], expediente: [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 })) }];
  paciente(a, 'Raul Pimenta', 3);
  return { lumiar: l, aroeira: a };
}
const CLINICAS = semeia();
const SESSOES = new Map();
let ERROS = 0;

class Erro extends Error {
  constructor(status, codigo, mensagem, seg) { super(mensagem); Object.assign(this, { status, codigo, seg }); }
}
const NAO = () => new Erro(404, 'nao_encontrado', 'Isto não existe mais.');
const VELHA = () => new Erro(409, 'versao_antiga', 'Outra pessoa mudou isto agora. Confira antes de salvar.');
const PASSOS = {
  marcado: ['confirmado', 'chegou', 'atendimento', 'faltou', 'cancelado'], confirmado: ['marcado', 'chegou', 'atendimento', 'faltou', 'cancelado'], chegou: ['marcado', 'confirmado', 'atendimento', 'faltou', 'cancelado'],
  atendimento: ['chegou', 'finalizado'], finalizado: [], faltou: ['marcado', 'chegou', 'cancelado'], cancelado: ['marcado'],
};
const avisa = (c, tipo, dado) => { for (const r of c.telas) r.write(`event: ${tipo}\ndata: ${JSON.stringify(dado)}\n\n`); };
const mudou = (c, x) => { avisa(c, 'compromisso', x); return x; };
function choque(c, n) {
  if (n.encaixe) return;
  for (const x of c.comps.values()) {
    if (x.id === n.id || x.encaixe || ['cancelado', 'faltou'].includes(x.situacao) || x.fim <= n.inicio || x.inicio >= n.fim) continue;
    if (x.profissional_id === n.profissional_id) throw new Erro(409, 'horario_ocupado', 'Este horário acabou de ser ocupado.');
    if (n.sala_id && x.sala_id === n.sala_id) throw new Erro(409, 'sala_ocupada', 'A sala já está em uso neste horário.');
  }
  for (const b of c.bloqueios.values()) if (b.fim > n.inicio && b.inicio < n.fim && (!b.profissional_id || b.profissional_id === n.profissional_id)) throw new Erro(409, 'bloqueado', `Horário fechado: ${b.motivo}.`);
}
const mais = (iso, min) => new Date(Date.parse(iso) + min * 6e4).toISOString().replace('.000Z', 'Z');
function avisosDe(c, r) {
  const al = c.alergias.get(r.paciente_id) ?? [];
  const v = [];
  r.itens.forEach((i, k) => {
    const m = MEDS.find((x) => x.id === i.medicamento_id);
    for (const a of al) if (m?.sub === sem(a.substancia)) v.push({ id: `alergia:${k}:${a.id}`, item: k, tipo: 'alergia', texto: `${i.nome} é da família da ${a.substancia.toLowerCase()}. ${a.reacao ?? ''}`.trim(), certeza: 'alta', trava: true });
    if (r.itens.findIndex((y) => sem(y.nome) === sem(i.nome)) < k) v.push({ id: `repetido:${k}`, item: k, tipo: 'repetido', texto: `${i.nome} já está nesta receita.`, certeza: 'alta', trava: false });
  });
  return v;
}
const gente = (c, i) => { const p = c.pacientes.get(i); if (!p) throw NAO(); return p; };
const verReceita = (c, r) => { const p = gente(c, r.paciente_id); const q = c.profs.find((x) => x.id === r.profissional_id); return { id: r.id, paciente: { id: p.id, nome: p.nome, nascimento: p.nascimento }, profissional: { id: q.id, nome: q.nome, conselho: q.conselho }, atendimento_id: r.atendimento_id, situacao: r.situacao, itens: r.itens.map((i) => ({ ...i, folha: [i.tipo, MEDS.find((m) => m.id === i.medicamento_id)?.tipo].includes('controlado') ? 'controlado' : [i.tipo, MEDS.find((m) => m.id === i.medicamento_id)?.tipo].includes('antibiotico') ? 'antibiotico' : 'simples' })), avisos: r.situacao === 'rascunho' ? avisosDe(c, r) : [], assinada_em: r.assinada_em, resumo_hash: r.resumo_hash, cancelada_motivo: r.cancelada_motivo, versao: r.versao }; };
const verAtend = (c, a) => { const p = gente(c, a.paciente_id); return { id: a.id, situacao: a.situacao, paciente: { id: p.id, nome: p.nome, nome_social: null, nascimento: p.nascimento, convenio: p.convenio }, alergias: c.alergias.get(p.id) ?? [], profissional: (({ id: i, nome }) => ({ id: i, nome }))(c.profs.find((x) => x.id === a.profissional_id)), compromisso_id: a.compromisso_id, ajuda_ia: [], ajuda_ia_contada_em: null, texto: a.texto, marcas: a.marcas, exame: a.exame, comecou_em: a.comecou_em, encerrado_em: a.encerrado_em, adendos: a.adendos, receitas: [...c.receitas.values()].filter((r) => r.atendimento_id === a.id).map(({ id: i, situacao, itens }) => ({ id: i, situacao, itens })), versao: a.versao }; };

/** [método, caminho, permissão, o que faz] */
const ROTAS = [
  ['GET', '/eu', null, ({ c, u }) => ({ usuario: { id: u.id, nome: u.nome, email: u.email, cargo: u.cargo, profissional_id: c.profs.find((p) => p.usuario_id === u.id)?.id ?? null, email_confirmado: u.confirmou ?? false }, clinica: { ...c.dados, suspensa: assinatura.noEu(hojeSP()).suspensa }, ...(PADRAO[u.cargo].includes('ConfigurarModulos') ? assinatura.noEu(hojeSP()).eu : {}), permissoes: PADRAO[u.cargo], modulos: c.modulos.filter((m) => m.padrao !== 'em_breve' && (m.padrao === 'fixo' || m.estado !== 'desligado')).map((m) => m.id) })],
  ['PUT', '/eu/pin', null, ({ u, b }) => { if (b.senha !== u.senha) throw new Erro(422, 'senha_errada', 'A senha não confere.'); u.pin = b.pin; }],
  ['PUT', '/eu/senha', null, ({ u, b }) => { if (b.atual !== u.senha) throw new Erro(422, 'senha_errada', 'A senha de agora não confere.'); u.senha = b.nova; }],
  ['POST', '/eu/conferir', null, ({ u, b }) => { if (b.senha !== u.senha) throw new Erro(422, 'senha_errada', 'A senha não confere.'); }],
  // Nenhuma mensagem sai daqui: o código é sempre 123456.
  ['POST', '/eu/email/codigo', null, () => {}],
  ['POST', '/eu/email/confirmar', null, ({ u, b }) => { if (b.codigo !== '123456') throw new Erro(422, 'codigo_errado', 'O código não confere.'); if (b.senha !== u.senha) throw new Erro(422, 'senha_errada', 'A senha não confere.'); u.confirmou = true; }],
  ['GET', '/modulos', 'ConfigurarModulos', ({ c }) => ({ itens: c.modulos })],
  ['PUT', '/modulos/:id', 'ConfigurarModulos', ({ c, p, b }) => {
    const m = c.modulos.find((x) => x.id === p.id); if (!m) throw NAO(); if (m.versao !== b.versao) throw VELHA();
    const d = c.modulos.find((x) => x.id === m.depende); if (b.estado !== 'desligado' && d && d.padrao !== 'fixo' && d.estado === 'desligado') throw new Erro(409, 'depende', `Ligue antes: ${d.nome}.`);
    Object.assign(m, { estado: b.estado, cargos: b.cargos, usuarios: b.usuarios, porcentagem: b.porcentagem, versao: m.versao + 1 }); avisa(c, 'modulos', {}); return m; }],
  ['GET', '/equipe', 'GerenciarUsuarios', ({ c }) => ({ itens: c.usuarios.map(({ id: i, nome, email, cargo }) => ({ id: i, nome, email, cargo, ativo: true, permissoes: PADRAO[cargo], mais: [], menos: [], tem_pin: true, versao: 1 })) })],
  ['POST', '/equipe', 'GerenciarUsuarios', ({ c, b }) => {
    if (!assinatura.cabeMaisUma(hojeSP(), c.usuarios.length)) throw new Erro(409, 'limite_do_plano', 'O plano da clínica não leva mais ninguém. Para entrar outra pessoa, aumente o plano ou encerre um acesso.');
    const n = { id: b.id, nome: b.nome, email: b.email, cargo: b.cargo, senha: b.senha, pin: null }; c.usuarios.push(n);
    return [201, { id: n.id, nome: n.nome, email: n.email, cargo: n.cargo, ativo: true, permissoes: PADRAO[n.cargo], mais: [], menos: [], tem_pin: false, versao: 1 }]; }],
  ['GET', '/pacientes', 'VerFichaPaciente', ({ c, q }) => { const w = sem(q.get('busca') ?? '').split(/\s+/).filter(Boolean); return { itens: [...c.pacientes.values()].filter((x) => { const n = sem(x.nome).split(' '); return w.every((y) => n.some((z) => z.startsWith(y))); }).sort((a, b) => a.nome.localeCompare(b.nome)).slice(0, 20), cursor: null }; }],
  ['POST', '/pacientes', 'EditarPaciente', ({ c, b }) => { const i = b.id ?? randomUUID(); if (!c.pacientes.has(i)) c.pacientes.set(i, { nome_social: null, nascimento: null, telefone: null, convenio: null, convenio_validade: null, cpf: null, email: null, ...b, id: i, versao: 1 }); return [201, { ...c.pacientes.get(i), proximo: null }]; }],
  ['GET', '/pacientes/:id', 'VerFichaPaciente', ({ c, p }) => ({ ...gente(c, p.id), proximo: [...c.comps.values()].filter((x) => x.paciente.id === p.id && x.inicio > agora() && !['cancelado', 'faltou'].includes(x.situacao)).sort((a, b) => a.inicio.localeCompare(b.inicio))[0] ?? null })],
  ['GET', '/agenda', 'VerAgenda', ({ c, q }) => { const de = em(q.get('de'), '00:00'); const ate = em(soma(q.get('ate'), 1), '00:00'); const dentro = (x) => x.fim > de && x.inicio < ate; return { agora: agora(), profissionais: c.profs.map(({ conselho, ...x }) => x), salas: c.salas, tipos: c.tipos, compromissos: [...c.comps.values()].filter(dentro), bloqueios: [...c.bloqueios.values()].filter(dentro) }; }],
  ['POST', '/agenda/compromissos', 'EditarAgenda', ({ c, b }) => {
    const ja = c.comps.get(b.id); if (ja) return [201, ja]; const pac = gente(c, b.paciente_id); const prof = c.profs.find((x) => x.id === b.profissional_id); if (!prof) throw NAO();
    const dur = b.duracao_min ?? prof.tipos.find((t) => t.id === b.tipo_id)?.duracao_min ?? 30;
    const n = { id: b.id ?? randomUUID(), paciente: { id: pac.id, nome: pac.nome }, profissional_id: prof.id, sala_id: b.sala_id ?? null, tipo_id: b.tipo_id, inicio: b.inicio, fim: mais(b.inicio, dur), situacao: 'marcado', encaixe: b.encaixe ?? false, nota: b.nota ?? null, chegou_em: null, comecou_em: null, terminou_em: null, versao: 1 };
    choque(c, n); c.comps.set(n.id, n); if (b.espera_id && c.espera.delete(b.espera_id)) avisa(c, 'espera', { id: b.espera_id }); return [201, mudou(c, n)]; }],
  ['GET', '/agenda/compromissos/:id', 'VerAgenda', ({ c, p }) => c.comps.get(p.id) ?? (() => { throw NAO(); })()],
  ['PATCH', '/agenda/compromissos/:id', 'EditarAgenda', ({ c, p, b }) => {
    const x = c.comps.get(p.id); if (!x) throw NAO(); if (x.versao !== b.versao) throw VELHA(); const n = { ...x };
    const dur = b.duracao_min ?? (Date.parse(x.fim) - Date.parse(x.inicio)) / 6e4; for (const k of ['profissional_id', 'sala_id', 'encaixe', 'nota', 'inicio']) if (k in b) n[k] = b[k]; n.fim = mais(n.inicio, dur); n.versao++;
    choque(c, n); c.comps.set(n.id, n); return mudou(c, n); }],
  ['POST', '/agenda/compromissos/:id/situacao', 'MovimentarFila', ({ c, p, b }) => {
    const x = c.comps.get(p.id); if (!x) throw NAO(); if (x.versao !== b.versao) throw VELHA(); if (!PASSOS[x.situacao].includes(b.para)) throw new Erro(409, 'passo_invalido', 'Este passo não cabe agora.');
    if (b.para === 'cancelado' && !b.motivo) throw new Erro(422, 'falta_motivo', 'Diga o motivo.'); const n = { ...x, situacao: b.para, versao: x.versao + 1 };
    if (b.para === 'chegou') n.chegou_em ??= agora(); if (b.para === 'confirmado' || b.para === 'marcado') n.chegou_em = null; if (b.para === 'atendimento') n.comecou_em = agora(); if (b.para === 'finalizado') n.terminou_em = agora(); c.comps.set(n.id, n); return mudou(c, n); }],
  ['GET', '/agenda/vagas', 'VerAgenda', ({ c, q }) => {
    const itens = []; const dur = c.tipos.find((t) => t.id === q.get('tipo_id'))?.duracao_min ?? 30;
    for (let d = 0; d < Number(q.get('dias') ?? 14) && itens.length < 60; d++) { const dia = soma(q.get('de'), d); const ds = new Date(`${dia}T12:00:00Z`).getUTCDay();
      for (const pr of c.profs.filter((x) => !q.get('profissional_id') || x.id === q.get('profissional_id'))) for (const e of pr.expediente.filter((x) => x.dia === ds)) for (let m = e.de_min; m + dur <= e.ate_min && itens.length < 60; m += 30) { const inicio = mais(em(dia, '00:00'), m); if (inicio < agora()) continue; const n = { id: '', profissional_id: pr.id, sala_id: pr.sala_id, inicio, fim: mais(inicio, dur) }; try { choque(c, n); itens.push({ profissional_id: pr.id, sala_id: pr.sala_id, inicio, fim: n.fim }); } catch { /* ocupado */ } } }
    return { itens }; }],
  ['GET', '/agenda/espera', 'VerAgenda', ({ c }) => ({ itens: [...c.espera.values()] })],
  ['POST', '/agenda/espera', 'EditarAgenda', ({ c, b }) => { const pac = gente(c, b.paciente_id); const n = { id: b.id ?? randomUUID(), paciente: { id: pac.id, nome: pac.nome }, profissional_id: b.profissional_id ?? null, tipo_id: b.tipo_id, preferencia: b.preferencia ?? null, criado_em: agora(), versao: 1 }; c.espera.set(n.id, n); avisa(c, 'espera', { id: n.id }); return [201, n]; }],
  ['DELETE', '/agenda/espera/:id', 'EditarAgenda', ({ c, p }) => { c.espera.delete(p.id); avisa(c, 'espera', { id: p.id }); }],
  ['POST', '/agenda/bloqueios', 'EditarAgenda', ({ c, b }) => { const n = { profissional_id: null, sala_id: null, ...b, id: b.id ?? randomUUID() }; c.bloqueios.set(n.id, n); avisa(c, 'recarregue', {}); return [201, n]; }],
  ['DELETE', '/agenda/bloqueios/:id', 'EditarAgenda', ({ c, p }) => { c.bloqueios.delete(p.id); avisa(c, 'recarregue', {}); }],
  ['POST', '/atendimentos', 'EditarProntuario', ({ c, u, b }) => {
    const prof = c.profs.find((x) => x.usuario_id === u.id); const ja = [...c.atends.values()].find((a) => a.id === b.id || (b.compromisso_id ? a.compromisso_id === b.compromisso_id : a.paciente_id === b.paciente_id && a.situacao === 'aberto' && a.profissional_id === prof.id)); if (ja) return verAtend(c, ja);
    const comp = b.compromisso_id && c.comps.get(b.compromisso_id); if (b.compromisso_id && !comp) throw NAO(); if (comp && comp.profissional_id !== prof.id) throw new Erro(409, 'outro_profissional', 'Este horário é de outra pessoa.'); if (comp && ['cancelado', 'faltou', 'finalizado'].includes(comp.situacao)) throw new Erro(409, 'nao_abre', 'Este horário já foi encerrado.'); const a = { id: b.id ?? randomUUID(), situacao: 'aberto', paciente_id: comp?.paciente.id ?? b.paciente_id, profissional_id: prof.id, compromisso_id: comp?.id ?? null, texto: '', marcas: [], exame: {}, comecou_em: agora(), encerrado_em: null, adendos: [], versao: 1 };
    c.atends.set(a.id, a); if (comp && comp.situacao !== 'atendimento') { const n = { ...comp, situacao: 'atendimento', comecou_em: agora(), versao: comp.versao + 1 }; c.comps.set(n.id, n); mudou(c, n); } return [201, verAtend(c, a)]; }],
  ['GET', '/atendimentos/:id', 'VerProntuario', ({ c, p }) => { const a = c.atends.get(p.id); if (!a) throw NAO(); return verAtend(c, a); }],
  ['PUT', '/atendimentos/:id/rascunho', 'EditarProntuario', ({ c, p, b }) => { const a = c.atends.get(p.id); if (!a) throw NAO(); if (a.situacao !== 'aberto') throw new Erro(409, 'encerrado', 'Este atendimento já foi encerrado.'); if (a.versao !== b.versao) throw VELHA(); for (const k of ['texto', 'marcas', 'exame']) if (k in b) a[k] = b[k]; a.versao++; return { versao: a.versao }; }],
  ['GET', '/atendimentos/:id/servicos', 'EditarProntuario', () => ({ itens: [], marcado: null })],
  ['POST', '/atendimentos/:id/encerrar', 'EditarProntuario', ({ c, u, p, b }) => { const a = c.atends.get(p.id); if (!a) throw NAO(); if (b.pin !== u.pin) throw new Erro(422, 'pin_errado', 'O PIN não conferiu.'); if (a.versao !== b.versao) throw VELHA(); if (!/Conduta\n\s*\S/.test(a.texto)) throw new Erro(422, 'falta_conduta', 'Escreva a conduta antes de encerrar.'); Object.assign(a, { situacao: 'encerrado', encerrado_em: agora(), versao: a.versao + 1 }); const x = c.comps.get(a.compromisso_id); if (x) { const n = { ...x, situacao: 'finalizado', terminou_em: agora(), versao: x.versao + 1 }; c.comps.set(n.id, n); mudou(c, n); } return { versao: a.versao, encerrado_em: a.encerrado_em, resumo_hash: 'b'.repeat(64) }; }],
  ['POST', '/atendimentos/:id/adendos', 'EditarProntuario', ({ c, u, p, b }) => { const a = c.atends.get(p.id); if (!a) throw NAO(); if (b.pin !== u.pin) throw new Erro(422, 'pin_errado', 'O PIN não conferiu.'); const n = { id: b.id ?? randomUUID(), texto: b.texto, autor: u.nome, criado_em: agora() }; a.adendos.push(n); return [201, n]; }],
  ['GET', '/pacientes/:id/linha', 'VerProntuario', ({ c, p }) => { const nome = (i) => { const q = c.profs.find((x) => x.id === i); return q.nome; }; return { itens: [...[...c.atends.values()].filter((a) => a.paciente_id === p.id).map((a) => ({ tipo: 'atendimento', id: a.id, quando: a.comecou_em, profissional: nome(a.profissional_id), resumo: a.texto.replace(/^Queixa\n/, '').split('\n')[0], situacao: a.situacao })), ...[...c.receitas.values()].filter((r) => r.paciente_id === p.id).map((r) => ({ tipo: 'receita', id: r.id, quando: r.criada_em, profissional: nome(r.profissional_id), resumo: r.itens.map((i) => i.nome).join(', '), situacao: r.situacao }))].sort((a, b) => b.quando.localeCompare(a.quando)), cursor: null }; }],
  ['GET', '/pacientes/:id/alergias', 'VerProntuario', ({ c, p }) => ({ itens: c.alergias.get(p.id) ?? [] })],
  ['POST', '/pacientes/:id/alergias', 'EditarProntuario', ({ c, p, b }) => { const n = { reacao: null, gravidade: 'desconhecida', ...b, id: b.id ?? randomUUID() }; c.alergias.set(p.id, [...(c.alergias.get(p.id) ?? []).filter((x) => x.id !== n.id), n]); return [201, n]; }],
  ['POST', '/pacientes/:id/alergias/:al/retirar', 'EditarProntuario', ({ c, p }) => { c.alergias.set(p.id, (c.alergias.get(p.id) ?? []).filter((x) => x.id !== p.al)); }],
  ['GET', '/frases', null, ({ c, u }) => { const m = new Map(); for (const f of c.frases) if (!f.dono || f.dono === u.id) if (f.dono || !m.has(f.atalho)) m.set(f.atalho, { atalho: f.atalho, texto: f.texto, minha: Boolean(f.dono) }); return { itens: [...m.values()] }; }],
  ['PUT', '/frases/:at', 'EditarProntuario', ({ c, u, p, b }) => { c.frases = c.frases.filter((f) => f.atalho !== p.at || f.dono !== u.id); c.frases.push({ atalho: p.at, texto: b.texto, dono: u.id }); }],
  ['DELETE', '/frases/:at', 'EditarProntuario', ({ c, u, p }) => { c.frases = c.frases.filter((f) => f.atalho !== p.at || f.dono !== u.id); }],
  ['GET', '/medicamentos', 'Prescrever', ({ q }) => { const w = sem(q.get('busca') ?? ''); return { itens: MEDS.filter((m) => sem(m.nome).split(' ').some((x) => x.startsWith(w)) || sem(m.nome).startsWith(w)).slice(0, 20).map(({ sub, ...m }) => m) }; }],
  ['POST', '/receitas', 'Prescrever', ({ c, u, b }) => { gente(c, b.paciente_id); const ja = c.receitas.get(b.id); if (ja) return [201, verReceita(c, ja)]; const r = { id: b.id ?? randomUUID(), paciente_id: b.paciente_id, atendimento_id: b.atendimento_id ?? null, profissional_id: c.profs.find((x) => x.usuario_id === u.id).id, situacao: 'rascunho', itens: b.itens, assinada_em: null, resumo_hash: null, cancelada_motivo: null, versao: 1, criada_em: agora() }; c.receitas.set(r.id, r); return [201, verReceita(c, r)]; }],
  ['GET', '/receitas/:id', 'VerProntuario', ({ c, p }) => { const r = c.receitas.get(p.id); if (!r) throw NAO(); return verReceita(c, r); }],
  ['PUT', '/receitas/:id', 'Prescrever', ({ c, p, b }) => { const r = c.receitas.get(p.id); if (!r) throw NAO(); if (r.situacao !== 'rascunho') throw new Erro(409, 'assinada', 'Receita assinada não muda.'); if (r.versao !== b.versao) throw VELHA(); r.itens = b.itens; r.versao++; return verReceita(c, r); }],
  ['POST', '/receitas/:id/assinar', 'Prescrever', ({ c, u, p, b }) => {
    const r = c.receitas.get(p.id); if (!r) throw NAO(); if (r.versao !== b.versao) throw VELHA(); if (!r.itens.length) throw new Erro(422, 'receita_vazia', 'A receita está em branco.'); if (r.itens.some((i) => /contínuo/i.test(i.instrucao) && /\bpor \d+ dias/i.test(i.instrucao))) throw new Erro(422, 'dois_prazos', 'Diz dias e também uso contínuo. Escolha um dos dois.'); if (r.itens.some((i) => !i.dose || !(i.vezes || i.se_precisar) || !(i.dias || i.continuo) || !i.quantidade)) throw new Erro(422, 'falta_como_tomar', 'Falta dizer como tomar.');
    for (const a of avisosDe(c, r)) { const v = b.cientes.find((x) => x.id === a.id); if (a.trava && (v?.justificativa ?? '').trim().length < 10) throw new Erro(409, 'falta_justificativa', 'Escreva por que mantém o remédio.'); if (!v) throw new Erro(409, 'aviso_sem_ciencia', 'Tem aviso que ninguém viu ainda.'); }
    if (b.pin !== u.pin) throw new Erro(422, 'pin_errado', 'O PIN não conferiu.'); Object.assign(r, { situacao: 'assinada', assinada_em: agora(), resumo_hash: createHash('sha256').update(JSON.stringify(r.itens)).digest('hex'), versao: r.versao + 1 }); return verReceita(c, r); }],
  ['DELETE', '/receitas/:id', 'Prescrever', ({ c, p }) => { const r = c.receitas.get(p.id); if (!r) throw NAO(); if (r.situacao !== 'rascunho') throw new Erro(409, 'assinada', 'Receita assinada não se descarta.'); c.receitas.delete(p.id); }],
  ['POST', '/receitas/:id/cancelar', 'Prescrever', ({ c, u, p, b }) => { const r = c.receitas.get(p.id); if (!r) throw NAO(); if (b.pin !== u.pin) throw new Erro(422, 'pin_errado', 'O PIN não conferiu.'); Object.assign(r, { situacao: 'cancelada', cancelada_motivo: b.motivo, versao: r.versao + 1 }); return verReceita(c, r); }],
  ...assinatura.rotas(hojeSP, Erro, PORTA),
].map(([m, r, perm, f]) => ({ m, perm, f, re: new RegExp(`^${r.replace(/:(\w+)/g, '(?<$1>[^/]+)')}$`) }));

const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.bin': 'application/octet-stream', '.json': 'application/json' };
const CSP = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; worker-src 'self' blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";
function arquivo(req, res, caminho) {
  let f = join(DIST, normalize(caminho));
  const casa = /^painel\./.test(req.headers.host ?? '') || caminho.startsWith('/plataforma') ? 'plataforma/index.html' : 'index.html';
  if (!existsSync(f) || statSync(f).isDirectory()) f = join(DIST, casa);
  if (!existsSync(f)) return res.writeHead(404).end('Rode npm run build.');
  const h = { 'content-type': MIME[extname(f)] ?? 'application/octet-stream', 'content-security-policy': CSP };
  if (caminho.startsWith('/pecas/')) h['cache-control'] = 'public, max-age=31536000, immutable';
  if ((req.headers['accept-encoding'] ?? '').includes('br') && existsSync(`${f}.br`)) { h['content-encoding'] = 'br'; f += '.br'; }
  res.writeHead(200, h).end(readFileSync(f));
}

/** Para os testes: PUT /falso {atraso, cai, cheio, assinatura, papel} muda o humor do servidor. */
let HUMOR = { atraso: 0, cai: false, cheio: 0, papel: 'dono' };

createServer(async (req, res) => {
  const url = new URL(req.url, 'http://x');
  let corpo = '';
  for await (const p of req) corpo += p;
  const manda = (status, v, h = {}) => res.writeHead(status, { 'content-type': 'application/json', ...h }).end(v === undefined ? '' : JSON.stringify(v));
  if (url.pathname === '/falso') {
    HUMOR = { ...HUMOR, ...JSON.parse(corpo) };
    if (HUMOR.assinatura && !assinatura.troca(HUMOR.assinatura)) return manda(422, { estados: Object.keys(assinatura.ESTADOS) });
    for (const c of Object.values(CLINICAS)) avisa(c, 'modulos', {});
    return manda(200, HUMOR);
  }
  if (assinatura.pagina(url, res)) return;
  if (!url.pathname.startsWith('/api/v1/')) return arquivo(req, res, url.pathname);
  const rota = url.pathname.slice(7);
  if (HUMOR.atraso) await new Promise((ok) => setTimeout(ok, HUMOR.atraso));
  try {
    if (HUMOR.cai) return req.socket.destroy();
    if (HUMOR.cheio > 0) { HUMOR.cheio--; throw new Erro(503, 'cheio', 'Muita gente ao mesmo tempo. Tentando de novo em instantes.', 1); }
    const c = CLINICAS[(req.headers.host ?? '').split('.')[0]] ?? CLINICAS.lumiar;
    if (req.method !== 'GET' && req.headers['x-silvea'] !== '1') throw new Erro(403, 'sem_acesso', 'Pedido sem a marca.');
    const b = corpo ? JSON.parse(corpo) : {};
    if (rota.startsWith('/plataforma/')) return manda(...painel(req.method, rota, url.searchParams, b, HUMOR.papel, hojeSP(), Erro));
    if (rota === '/clinica') return manda(200, { ...c.dados, recupera: true });
    if (rota === '/entrar/esqueci') return manda(204);
    // O link do servidor falso: `/entrar#nova=` e 64 vezes a letra a. Troca a senha da primeira pessoa da clínica.
    if (rota === '/entrar/nova-senha') { if (b.token !== 'a'.repeat(64)) throw new Erro(422, 'link_vencido', 'Este link venceu ou já foi usado. Peça outro.'); c.usuarios[0].senha = b.nova; return manda(200, { email: c.usuarios[0].email }); }
    if (rota === '/entrar') {
      const u = c.usuarios.find((x) => x.email === b.email?.trim().toLowerCase());
      if (!u || u.senha !== b.senha) { if (++ERROS >= 5) { ERROS = 0; throw new Erro(429, 'muitas_tentativas', 'Muitas tentativas. Espere 60 segundos.', 60); } throw new Erro(422, 'entrada_errada', 'E-mail ou senha não conferem.'); }
      const t = randomUUID(); SESSOES.set(t, { c, u }); return manda(204, undefined, { 'set-cookie': `silvea_sessao=${t}; Path=/; HttpOnly; SameSite=Lax` });
    }
    const t = /silvea_sessao=([\w-]+)/.exec(req.headers.cookie ?? '')?.[1];
    const s = SESSOES.get(t);
    if (!s || s.c !== c) throw new Erro(401, 'sem_sessao', 'Entre de novo para continuar.');
    if (rota === '/sair') { SESSOES.delete(t); return manda(204); }
    if (rota === '/ao-vivo') {
      res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' }).write(': oi\n\n');
      c.telas.add(res); const v = setInterval(() => res.write(': vivo\n\n'), 20_000); req.on('close', () => { clearInterval(v); c.telas.delete(res); }); return;
    }
    for (const r of ROTAS) {
      const m = r.m === req.method && r.re.exec(rota);
      if (!m) continue;
      if (r.perm && !PADRAO[s.u.cargo].includes(r.perm)) throw new Erro(403, 'sem_acesso', 'Seu acesso não inclui esta ação.');
      const v = r.f({ c, u: s.u, b, de: req.headers.origin ?? `http://${req.headers.host}`, q: url.searchParams, p: Object.fromEntries(Object.entries(m.groups ?? {}).map(([k, x]) => [k, decodeURIComponent(x)])) });
      return Array.isArray(v) ? manda(v[0], v[1]) : v === undefined ? manda(204) : manda(200, v);
    }
    throw NAO();
  } catch (e) {
    if (!(e instanceof Erro)) console.error(e);
    const x = e instanceof Erro ? e : new Erro(500, 'interno', 'Algo falhou aqui. Nada foi salvo.');
    manda(x.status, { erro: { codigo: x.codigo, mensagem: x.message } }, x.seg ? { 'retry-after': String(x.seg) } : {});
  }
}).listen(PORTA, () => console.log(`Servidor de mentira em http://lumiar.localhost:${PORTA}`));
