const CHAVE = 'silvea.recarregou';
/**
 * Depois de publicar uma versão nova, a peça antiga some do servidor: recarrega, e uma vez só por minuto. Sem internet a
 * peça também não vem, e aí recarregar derrubaria a tela com a consulta aberta: só recarrega se o servidor responder.
 */
export async function recarrega(agora: number, porta: string, vai: () => void): Promise<boolean> {
  if (!navigator.onLine || agora - Number(sessionStorage.getItem(CHAVE) ?? 0) < 60_000) return false;
  const r = await fetch(porta, { cache: 'no-store', credentials: 'omit' }).catch(() => null);
  if (!r?.ok) return false;
  sessionStorage.setItem(CHAVE, String(agora));
  vai();
  return true;
}
