/** Para onde ir depois de entrar. Só aceita caminho de dentro do sistema. */
export function destino(volta: string | null): string {
  return volta && /^\/(?![/\\])[\w\-/?=&%.+:~!'()*,;@$]*$/.test(volta) && !volta.startsWith('/entrar') ? volta : '/';
}
