import { expect, it } from 'vitest';
import { arquivo } from '../../ferramentas/remedios.mjs';
import { DOIS, NUNCA_SO, UM } from './nomes';

it('os nomes são os que o catálogo e o servidor têm hoje: mudou lá, rode web/ferramentas/remedios.mjs', () => {
  const daqui = arquivo();
  for (const v of [UM, DOIS, NUNCA_SO]) expect(daqui.includes(`'${v}'`)).toBe(true);
});
it('palavra de todo dia não é nome de remédio', () => {
  const um = new Set(UM.split(','));
  expect(['constante', 'visual', 'concerta', 'opera', 'pressa', 'agora', 'depois', 'noite', 'febre', 'exame'].filter((x) => um.has(x))).toEqual([]);
});
