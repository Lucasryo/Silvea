/** Olha já, olha de tempos em tempos e olha ao voltar para a aba. Aba escondida não gasta o servidor. */
export function deTempos(olha: () => unknown, ms: number): void {
  $effect(() => {
    void olha();
    const t = setInterval(() => void (document.hidden || olha()), ms);
    const volta = (): void => void (document.hidden || olha());
    document.addEventListener('visibilitychange', volta);
    return () => {
      clearInterval(t);
      document.removeEventListener('visibilitychange', volta);
    };
  });
}
