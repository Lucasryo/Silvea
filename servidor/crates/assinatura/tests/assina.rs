//! Do `.pfx` ao PDF assinado, conferido por quem não é daqui: `openssl` e, se houver na máquina, o `pdfsig`.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::{fs, path::Path, process::Command};

use assinatura::{
    certificado::{self, Erro},
    cms::Carimbo,
    pdf, pfx,
    saude::{self, Documento},
    teste::{CNPJ, CPF, SENHA, cadeia},
};
use time::{OffsetDateTime, UtcOffset};

/// Dentro da pasta de compilação, que não vai para o repositório.
const PASTA: &str = env!("CARGO_TARGET_TMPDIR");

fn agora() -> OffsetDateTime {
    OffsetDateTime::now_utc().to_offset(UtcOffset::from_hms(-3, 0, 0).unwrap())
}

fn abre(p: &[u8]) -> certificado::Chaveiro {
    certificado::abre_pfx(p, SENHA, agora()).unwrap()
}

fn assinado(p: &[u8], carimbo: Option<&dyn Carimbo>) -> Vec<u8> {
    let c = abre(p);
    let papel = papel::desenha(&papel::exemplos::receita()).unwrap();
    let pedido = pdf::Pedido {
        chave: &c.chave,
        cadeia: &c.cadeia,
        titular: &c.lido.titular,
        em: agora(),
        marcas: &saude::marcas(Documento::Receita, "CRM", "123456", "SP", ""),
        carimbo,
    };
    let sai = pdf::assina(&papel, &pedido).unwrap();
    assert!(sai.starts_with(&papel), "o original mudou");
    sai
}

#[test]
fn le_quem_e_o_titular() {
    let c = cadeia();
    for p in [&c.pessoa, &c.pessoa_antigo, &c.pessoa_4096] {
        let a = abre(p);
        assert_eq!(a.lido.titular, "MARINA FALCÃO");
        assert_eq!((a.lido.cpf.as_deref(), a.lido.cnpj.as_deref()), (Some(CPF), None));
        assert_eq!(a.lido.emissor, "AC Inventada para Teste");
        assert_eq!(a.cadeia.len(), 3);
    }
    let e = abre(&c.empresa).lido;
    assert_eq!((e.cpf.as_deref(), e.cnpj.as_deref()), (None, Some(CNPJ)));
}

#[test]
fn recusa_o_que_nao_serve_e_diz_por_que() {
    let c = cadeia();
    let tenta = |p: &[u8], s: &str| certificado::abre_pfx(p, s, agora()).err().unwrap();
    assert!(matches!(tenta(&c.pessoa, "errada"), Erro::Pfx(pfx::Erro::Senha)));
    assert!(matches!(tenta(&c.pessoa_antigo, "errada"), Erro::Pfx(pfx::Erro::Senha)));
    assert!(matches!(tenta(b"%PDF-1.7", SENHA), Erro::Pfx(pfx::Erro::Formato)));
    assert!(matches!(tenta(&c.vencido, SENHA), Erro::Vencido(_)));
    let antes = certificado::abre_pfx(&c.pessoa, SENHA, agora() - time::Duration::days(3650)).err().unwrap();
    assert!(matches!(antes, Erro::Cedo(_)), "ainda não começou a valer");
    assert!(matches!(tenta(&c.de_fora, SENHA), Erro::ForaDaCadeia));
    assert!(matches!(tenta(&c.curva, SENHA), Erro::Chave));
    for (n, p) in c.nao_assinam.iter().enumerate() {
        assert!(matches!(tenta(p, SENHA), Erro::NaoAssina), "{n}");
    }
    for (n, p) in c.mal_emitidos.iter().enumerate() {
        assert!(matches!(tenta(p, SENHA), Erro::ForaDaCadeia), "{n}");
    }
    // Arquivo cortado ou mexido em qualquer lugar: erro, nunca queda.
    for n in (0..c.pessoa.len()).step_by(37) {
        assert!(certificado::abre_pfx(&c.pessoa[..n], SENHA, agora()).is_err());
        let mut m = c.pessoa_antigo.clone();
        if let Some(b) = m.get_mut(n) {
            *b ^= 0x55;
        }
        let _ = certificado::abre_pfx(&m, SENHA, agora());
    }
}

/// Troca todo tamanho fechado por aberto, como faz o NSS e o Windows antigo. Texto de bytes fica como está: a marca
/// do arquivo cobre o miolo dele.
fn afrouxa(d: &[u8]) -> Vec<u8> {
    let mut sai = vec![];
    let mut r = d;
    while r.len() > 1 {
        let (n, c) = match r[1] {
            l if l < 0x80 => (usize::from(l), 2),
            0x81 => (usize::from(r[2]), 3),
            0x82 => (usize::from(r[2]) << 8 | usize::from(r[3]), 4),
            _ => panic!("grande"),
        };
        let miolo = &r[c..c + n];
        if r[0] & 0x20 != 0 {
            sai.extend([r[0], 0x80]);
            sai.extend(afrouxa(miolo));
            sai.extend([0, 0]);
        } else if r[0] == 4 && n > 64 {
            // E o texto comprido em dois pedaços.
            sai.extend([0x24, 0x80]);
            for p in [&miolo[..32], &miolo[32..]] {
                sai.extend([4, 0x82, (p.len() >> 8) as u8, p.len() as u8]);
                sai.extend(p);
            }
            sai.extend([0, 0]);
        } else {
            sai.extend(&r[..c + n]);
        }
        r = &r[c + n..];
    }
    sai
}

#[test]
fn abre_pfx_com_tamanho_aberto() {
    assert_eq!(abre(&afrouxa(&cadeia().pessoa_antigo)).lido.titular, "MARINA FALCÃO");
}

fn roda(nome: &str, args: &[&str]) -> Option<(bool, String)> {
    let s = Command::new(nome).args(args).current_dir(PASTA).output().ok()?;
    let t = String::from_utf8_lossy(&s.stdout).into_owned() + &String::from_utf8_lossy(&s.stderr);
    Some((s.status.success(), t))
}

/// Separa a mensagem e o que ela cobre, como faz qualquer validador.
fn separa(pdf: &[u8], nome: &str) {
    let t = String::from_utf8_lossy(pdf);
    let faixa = &t[t.rfind("/ByteRange[").unwrap() + 11..];
    let n: Vec<usize> = faixa[..faixa.find(']').unwrap()].split(' ').map(|n| n.parse().unwrap()).collect();
    let coberto = [&pdf[..n[1]], &pdf[n[2]..n[2] + n[3]]].concat();
    let cms: Vec<u8> = pdf[n[1] + 1..n[2] - 1]
        .chunks(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect();
    let pasta = Path::new(PASTA);
    fs::write(pasta.join(format!("{nome}.raiz")), &cadeia().raiz_pem).unwrap();
    fs::write(pasta.join(format!("{nome}.dados")), coberto).unwrap();
    fs::write(pasta.join(format!("{nome}.cms")), cms).unwrap();
    fs::write(pasta.join(format!("{nome}.pdf")), pdf).unwrap();
}

fn openssl_confere(nome: &str) -> bool {
    let (dados, cms, raiz) = (format!("{nome}.dados"), format!("{nome}.cms"), format!("{nome}.raiz"));
    let (certo, t) = roda(
        "openssl",
        &[
            "cms",
            "-verify",
            "-inform",
            "DER",
            "-in",
            &cms,
            "-content",
            &dados,
            "-binary",
            "-CAfile",
            &raiz,
            "-purpose",
            "any",
            "-out",
            "/dev/null",
        ],
    )
    .unwrap();
    assert_eq!(certo, t.contains("erification successful"), "{t}");
    certo
}

#[test]
fn assina_e_os_de_fora_confirmam() {
    for (nome, p) in [("dois", &cadeia().pessoa), ("quatro", &cadeia().pessoa_4096)] {
        let sai = assinado(p, None);
        assert!(pdf::confere(&sai).is_some());
        separa(&sai, nome);
        assert!(openssl_confere(nome));

        let (_, t) = roda(
            "openssl",
            &["cms", "-cmsout", "-print", "-noout", "-inform", "DER", "-in", &format!("{nome}.cms")],
        )
        .unwrap();
        for tem in [
            "2.16.76.1.7.1.11.1.3",
            "id-smime-aa-signingCertificateV2",
            "id-smime-aa-ets-sigPolicyId",
            "PA_PAdES_AD_RB_v1_3.der",
            "sha256WithRSAEncryption",
        ] {
            assert!(t.contains(tem), "falta {tem}\n{t}");
        }
        assert!(!t.contains("signingTime"));

        let texto = String::from_utf8_lossy(&sai);
        for tem in [
            "/2.16.76.1.12.1.1()",
            "/2.16.76.1.4.2.2.1(123456)",
            "/2.16.76.1.4.2.2.2(SP)",
            "ETSI.CAdES.detached",
        ] {
            assert!(texto.contains(tem), "falta {tem}");
        }
        assert!(!texto.contains("/Perms"));

        if let Some((_, t)) = roda("pdfsig", &["-nocert", &format!("{nome}.pdf")]) {
            assert!(t.contains("Signature is Valid.") && t.contains("Total document signed"), "{t}");
            assert!(t.contains("ETSI.CAdES.detached"), "{t}");
        }
    }
}

#[test]
fn um_byte_diferente_e_a_assinatura_cai() {
    let sai = assinado(&cadeia().pessoa, None);
    // O vão da própria assinatura é o único trecho que ela não cobre. Em bytes: o PDF não é texto.
    let comeco = sai.windows(10).rposition(|j| j == b"/Contents<").unwrap() + 10;
    let vao = comeco..comeco + sai[comeco..].iter().position(|b| *b == b'>').unwrap();
    for (n, onde) in [100, sai.len() / 4, sai.len() - 60].into_iter().enumerate() {
        assert!(!vao.contains(&onde), "{onde}");
        let mut m = sai.clone();
        m[onde] ^= 1;
        assert!(pdf::confere(&m).is_none(), "{onde}");
        let nome = format!("mexido{n}");
        separa(&m, &nome);
        assert!(!openssl_confere(&nome), "{onde}");
        if let Some((_, t)) = roda("pdfsig", &["-nocert", &format!("{nome}.pdf")]) {
            assert!(!t.contains("Signature is Valid."), "{t}");
        }
    }
    // Mexer na própria assinatura também derruba: ela é o fim da mensagem, antes dos zeros que sobram.
    let fim = vao.start + sai[vao.clone()].iter().rposition(|b| *b != b'0').unwrap() - 40;
    let mut m = sai.clone();
    m[fim] = if m[fim] == b'0' { b'1' } else { b'0' };
    assert!(pdf::confere(&sai).is_some() && pdf::confere(&m).is_none(), "a conta não fecha e passou");
    // Texto posto no fim não está coberto: também não vale.
    let mut mais = sai;
    mais.extend_from_slice(b"\n% mais uma linha");
    assert!(pdf::confere(&mais).is_none());
}

struct DeMentira;
impl Carimbo for DeMentira {
    fn carimba(&self, _: &[u8; 32]) -> Result<Vec<u8>, String> {
        // Uma sequência qualquer: aqui só se confere que a porta existe e que a política muda.
        Ok(vec![0x30, 0x03, 0x02, 0x01, 0x05])
    }
}

#[test]
fn com_carimbo_a_politica_passa_a_ser_a_de_tempo() {
    let sai = assinado(&cadeia().pessoa, Some(&DeMentira));
    separa(&sai, "carimbo");
    let (_, t) =
        roda("openssl", &["cms", "-cmsout", "-print", "-noout", "-inform", "DER", "-in", "carimbo.cms"])
            .unwrap();
    assert!(t.contains("2.16.76.1.7.1.12.1.3") && t.contains("id-smime-aa-timeStampToken"), "{t}");
    assert!(openssl_confere("carimbo"));
}

#[test]
fn nao_assina_pdf_de_fora() {
    let c = abre(&cadeia().pessoa);
    let pedido = pdf::Pedido {
        chave: &c.chave,
        cadeia: &c.cadeia,
        titular: "x",
        em: agora(),
        marcas: &[],
        carimbo: None,
    };
    for d in [&b""[..], b"%PDF-1.7\nstartxref\n99999\n%%EOF", b"startxref"] {
        assert!(pdf::assina(d, &pedido).is_err());
    }
    // Assinar duas vezes por engano também não.
    assert!(pdf::assina(&assinado(&cadeia().pessoa, None), &pedido).is_err());
}
