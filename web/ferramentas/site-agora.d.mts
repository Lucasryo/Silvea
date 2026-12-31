import type { Empresa, PlanoNoSite } from './site-planos.mjs';
export const PLANOS: PlanoNoSite[];
export const EMPRESA: Empresa;
export const RESERVA: Record<string, string>;
export function agora(nome: string, como?: string): string;
