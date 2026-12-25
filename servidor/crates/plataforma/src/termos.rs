//! O que a gerência aceita ao abrir a clínica. Mudou uma palavra, mude a versão: o aceite guarda a versão, o resumo do
//! texto e a hora. É minuta: precisa da leitura de um advogado antes de a porta abrir.

use nucleo::sessao::resume;

pub const VERSAO: &str = "2026-12-24";

/// Título e parágrafo de cada parte.
pub const PARTES: &[(&str, &str)] = &[
    (
        "O que é a Silvea",
        "Um sistema para cuidar da clínica: agenda, atendimento, papéis e gestão. Quem decide sobre cada paciente é você. A Silvea organiza e sugere, nunca diagnostica nem prescreve.",
    ),
    (
        "Os dados são seus",
        "O que a clínica escreve é da clínica. Pela lei de proteção de dados, você é o controlador e a Silvea é o operador: guarda e trata só para o sistema funcionar, e não vende nem usa para outro fim.",
    ),
    (
        "O período de teste",
        "Quando o convite tem período de teste, ele começa hoje e o prazo aparece na tela. Nada é cobrado sozinho. Quando o prazo acaba, uma pessoa da Silvea fala com você.",
    ),
    (
        "Se você não continuar",
        "Os dados não ficam presos. Mesmo depois do teste, e mesmo se a clínica ficar só para leitura, dá para ver tudo e levar tudo embora.",
    ),
    (
        "O que cabe a você",
        "Usar o seu próprio nome e o seu próprio registro, não emprestar a senha nem o PIN, e pôr no sistema só pacientes que a clínica atende.",
    ),
    (
        "Segurança",
        "A conexão é cifrada, cada clínica só enxerga o que é dela e o histórico diz quem fez o quê. Se algo sério acontecer com os dados, a Silvea avisa a clínica.",
    ),
];

pub fn resumo() -> [u8; 32] {
    let t: Vec<String> = PARTES.iter().map(|(t, p)| format!("{t}\n{p}")).collect();
    resume(&format!("{VERSAO}\n{}", t.join("\n")))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// Quem mexeu no texto e esqueceu a versão descobre aqui: aceites diferentes não podem ter o mesmo nome.
    #[test]
    fn texto_novo_pede_versao_nova() {
        let r: String = resumo().iter().take(4).map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            (VERSAO, r.as_str()),
            ("2026-12-24", "38193119"),
            "mudou o texto: mude a versão e este resumo"
        );
    }
}
