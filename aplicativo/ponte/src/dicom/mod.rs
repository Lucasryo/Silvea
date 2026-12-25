//! DICOM na rede da clínica: quem entra (`rede`), as mensagens (`comando`), a imagem que chega (`rede`), a lista de
//! trabalho (`lista`) e a cópia para o PACS (`pacs`).

pub mod comando;
pub mod formato;
pub mod pacs;
pub mod rede;
pub mod trabalho;

/// Quem somos, para o aparelho. Fixos: mudar aqui muda o sha256 de cada arquivo e quebra a conta de repetidos.
pub const CLASSE: &str = "2.25.263615356354767554672266729485774391005";
pub const NOME: &str = "SILVEA_PONTE";

pub const ECO: &str = "1.2.840.10008.1.1";
pub const LISTA: &str = "1.2.840.10008.5.1.4.31";
/// Toda classe de imagem e documento que se guarda, também as antigas, que ultrassom velho ainda usa.
pub const GUARDAR: &str = "1.2.840.10008.5.1.4.1.1.";

/// Nome de aparelho na rede (AE title): até 16 sinais, sem espaço em volta. Vem de fora, então só passa o que se lê.
pub fn ae(t: &str) -> String {
    let t: String = t.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').collect();
    t.trim().chars().take(16).collect()
}

pub fn uid_certo(u: &str) -> bool {
    !u.is_empty() && u.len() <= 64 && u.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}
