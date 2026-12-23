import { expect, it, vi } from 'vitest';
import { SISTEMAS } from '../areas/sistemas';
import { jeitoDe, menuDe, nomeDoTipo, oQueMuda, partesDe, recursos, TELA, TIPOS } from './tipos';

const nomes = (l: { nome: string }[]): string[] => l.map((x) => x.nome);
it('o nome de cada tela é o mesmo que a clínica lê', async () => {
  // As telas da clínica trazem o roteador, que lê o endereço ao nascer.
  vi.stubGlobal('location', { pathname: '/', search: '' });
  vi.stubGlobal('addEventListener', () => {});
  vi.stubGlobal('document', { addEventListener: () => {} });
  const { TELAS } = await import('../nucleo/telas');
  for (const raiz of new Set(TIPOS.flatMap((a) => SISTEMAS[a].menu))) expect([raiz, TELA[raiz]]).toEqual([raiz, TELAS.find((t) => t.raiz === raiz)?.nome]);
});
it('todo recurso de área tem nome de gente', () => {
  for (const m of TIPOS.flatMap((a) => SISTEMAS[a].partes).flatMap((p) => p.modulo ?? [])) expect(recursos([m])).toMatch(/^[A-ZÀ-Ú]/);
});
it('o tipo se lê com a principal primeiro', () => {
  expect(nomeDoTipo(['odonto'])).toBe('Odontologia');
  expect(nomeDoTipo(['odonto', 'medica', 'psicologia'])).toBe('Odontologia, clínica médica e psicologia');
});
it('quem atende vê a consulta, e o balcão não', () => {
  expect(nomes(menuDe(['veterinaria'], false, 'equipe'))).toEqual(['Agenda', 'Atendimento', 'Animais', 'Tutores', 'Internação', 'Cirurgias', 'Vacinas', 'Receitas', 'Documentos', 'Recados']);
  expect(nomes(menuDe(['veterinaria'], true, 'equipe'))).toEqual(['Agenda', 'Animais', 'Tutores', 'Vacinas', 'Documentos', 'Contatos', 'Recados']);
  expect(nomes(menuDe(['medica'], false, 'equipe'))).not.toContain('Infusão');
  expect(nomes(menuDe(['medica'], false, 'equipe', ['infusao']))).toContain('Infusão');
});
it('sozinha faz os dois papéis e não tem recado interno', () => {
  const m = nomes(menuDe(['nutricao'], false, 'sozinho'));
  expect(m).toContain('Contatos');
  expect(m).not.toContain('Recados');
  expect(TIPOS.filter((a) => jeitoDe(a) === 'sozinho')).toEqual(['nutricao', 'psicologia']);
});
it('o que o plano não leva sai da consulta', () => {
  expect(partesDe('veterinaria', ['internacao']).map((p) => p.id)).not.toContain('internacao');
});
it('a troca diz o que entra, o que sai e a palavra que muda', () => {
  const t = oQueMuda({ ids: ['odonto'], jeito: 'equipe' }, { ids: ['veterinaria'], jeito: 'equipe' });
  expect(t.entram).toEqual(['Tutores', 'Internação', 'Cirurgias', 'Vacinas', 'Exame e peso', 'Prevenção', 'Dose e receita', 'Cirurgia', 'Fotos', 'Em casa']);
  expect(t.saem).toEqual(['Boca em 3D', 'Boca e plano']);
  expect(t.palavras).toEqual(['paciente vira animal']);
  expect(oQueMuda({ ids: ['psicologia'], jeito: 'equipe' }, { ids: ['psicologia'], jeito: 'sozinho' })).toEqual({ entram: [], saem: ['Recados', 'Salas', 'Repasses', 'Equipe'], palavras: [] });
});
