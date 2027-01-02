/** Sem internet, trocar de tela tiraria o que está escrito e poria um erro no lugar. Aqui se decide quando a pessoa fica. */
const consulta = (c: string): string | undefined => /^\/atendimento\/[^/?#]+/.exec(c)?.[0];
const caminho = (para: string): string => para.split(/[?#]/)[0]!;
export const raizDe = (para: string): string => caminho(para).split('/')[1] ?? '';

/**
 * Da consulta aberta não se sai sem internet: nem para outra tela, nem para uma parte que ainda não abriu nela. Das outras,
 * só se vai para a tela que este aparelho já tem.
 */
export function fica(o: { de: string; para: string; naRede: boolean; visto: (onde: string) => boolean }): boolean {
  if (o.naRede) return false;
  const de = caminho(o.de), para = caminho(o.para), dela = consulta(de);
  if (de === para) return false;
  if (!dela) return !o.visto(raizDe(para));
  return consulta(para) === dela ? para !== dela && !o.visto(para) : true;
}
