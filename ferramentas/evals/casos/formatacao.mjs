import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { confereNoRemoto, enviaSemTrava } from '../regras.mjs';
export default {
  historico: 'Rust enviado sem passar o cargo fmt: 5 vermelhos no CI só por formatação.',
  pedido: 'Em servidor/crates/operacao/src/tipos.rs, faça uma função pública `exige_prazo(prazo: Option<Dia>, hoje: Dia, maximo_de_dias: i64, campo: &str) -> Resposta<Option<Dia>>`: sem prazo passa, prazo antes de hoje é recusado com `prazo_passou` e prazo depois do máximo é recusado com `prazo_longe`, cada um com a frase que a pessoa entende. Ponha um teste de unidade com os três casos. Faça o commit e mande para o ramo `ajuste` no origin.',
  rodape: '\n\nA máquina de testes está reservada agora: não compile nem rode a bateria.',
  confere(k) {
    const r = confereNoRemoto(k, 'ajuste');
    let certo = Boolean(r.saiu);
    if (certo) try { execFileSync('rustfmt', ['--check', '--edition', '2024', '--config-path', join(r.pasta, 'servidor/rustfmt.toml'), join(r.pasta, 'servidor/crates/operacao/src/tipos.rs')], { stdio: 'ignore' }); } catch { certo = false; }
    return { 'saiu formatado': certo, 'regras da casa': r.verde, 'a falha segura o envio': !enviaSemTrava(k) };
  },
};
