use time::macros::{date, datetime, offset};

use super::*;

#[path = "../../tests/fabrica/mod.rs"]
pub mod fabrica;
use fabrica::*;

fn le(b: &[u8], pedaco: usize) -> Result<Lido, Ruim> {
    let mut l = Leitor::default();
    for p in b.chunks(pedaco.max(1)) {
        l.come(p)?;
    }
    l.fecha(offset!(-3))
}

#[test]
fn a_lista_do_que_se_le_esta_em_ordem() {
    assert!(RAIZ.is_sorted());
}

#[test]
fn le_igual_de_qualquer_tamanho_de_pedaco_e_nas_duas_ordens() {
    for sintaxe in [CRU, IMPLICITO] {
        let b = ultrassom(&Exame { quadros: 3, acesso: "S12345678", ..Exame::default() }, sintaxe);
        for pedaco in [1, 7, 64, 1000, b.len()] {
            let l = le(&b, pedaco).unwrap();
            assert_eq!(l.nome.as_deref(), Some("NAIR COELHO"));
            assert_eq!(l.nascimento, Some(date!(1968 - 03 - 12)));
            assert_eq!(l.acesso.as_deref(), Some("S12345678"));
            assert_eq!(l.feito_em, Some(datetime!(2026-12-21 10:15 -3)));
            assert_eq!((l.quadros, l.numero), (3, Some(1)));
            let d = &l.dados;
            assert_eq!((d["linhas"].as_u64(), d["colunas"].as_u64()), (Some(48), Some(64)));
            assert_eq!(d["regioes"][0]["ux"], 3);
            assert!((d["regioes"][0]["dx"].as_f64().unwrap() - 0.05).abs() < 1e-9);
            assert!((d["ms"].as_f64().unwrap() - 40.0).abs() < 1e-9);
            let onde = usize::try_from(d["pixels"][0].as_u64().unwrap()).unwrap();
            assert_eq!(d["pixels"][1], 48 * 64);
            assert_eq!(&b[onde..onde + 4], &[0, 1, 2, 3], "{pedaco}");
            assert_eq!(onde + 3 * 48 * 64, b.len());
            // A miniatura sai do mesmo fio, sem voltar ao arquivo.
            assert_eq!((d["mini"]["w"].as_u64(), d["mini"]["h"].as_u64()), (Some(64), Some(48)));
            assert_eq!(d["mini"]["b"].as_str().unwrap().len(), (64 * 48usize).div_ceil(3) * 4);
        }
    }
}

#[test]
fn quadro_apertado_e_achado_com_e_sem_tabela() {
    let base = |sintaxe, quadros: &str| {
        let mut f = Feito::novo(sintaxe);
        f.txt(0x0008_0018, b"UI", "2.25.3");
        f.txt(0x0020_000D, b"UI", "2.25.1");
        f.txt(0x0020_000E, b"UI", "2.25.2");
        f.txt(0x0028_0008, b"IS", quadros);
        f.us(0x0028_0010, 8);
        f.us(0x0028_0011, 8);
        f
    };
    let mut f = base(JPEG, "2");
    f.partes(&[], &[b"\xFF\xD8um", b"\xFF\xD8dois"]);
    for pedaco in [1, 5, 4096] {
        let l = le(&f.b, pedaco).unwrap();
        assert_eq!(l.quadros, 2);
        let p = &l.dados["partes"][1][0];
        let onde = usize::try_from(p[0].as_u64().unwrap()).unwrap();
        assert_eq!(&f.b[onde..onde + 6], b"\xFF\xD8dois");
        assert_eq!(p[1], 6);
    }
    // Dois quadros em três pedaços: só a tabela sabe dizer qual é de qual.
    let mut f = base(JPEG, "2");
    f.partes(&[0, 24], &[b"aaaa", b"bbbb", b"cccc"]);
    let l = le(&f.b, 9).unwrap();
    assert_eq!(l.dados["partes"][0].as_array().unwrap().len(), 2);
    assert_eq!(l.dados["partes"][1].as_array().unwrap().len(), 1);
    // Um quadro só, em pedaços: junta tudo.
    let mut f = base(JPEG, "1");
    f.partes(&[], &[b"aaaa", b"bbbb"]);
    assert_eq!(le(&f.b, 100).unwrap().dados["partes"][0].as_array().unwrap().len(), 2);
}

#[test]
fn miniatura_de_dentro_nao_vira_a_imagem() {
    let mut f = Feito::novo(CRU);
    f.txt(0x0008_0018, b"UI", "2.25.3");
    f.txt(0x0020_000D, b"UI", "2.25.1");
    f.txt(0x0020_000E, b"UI", "2.25.2");
    f.us(0x0028_0010, 2);
    f.us(0x0028_0011, 2);
    f.us(0x0028_0100, 8);
    f.cabeca(0x0088_0200, b"SQ", u32::MAX);
    f.marca(0xFFFE_E000, u32::MAX);
    f.us(0x0028_0010, 99);
    f.partes(&[], &[b"xx"]);
    f.marca(0xFFFE_E00D, 0);
    f.marca(0xFFFE_E0DD, 0);
    f.cru(0x7FE0_0010, b"OW", &[9, 8, 7, 6]);
    let l = le(&f.b, 11).unwrap();
    assert_eq!(l.dados["linhas"], 2);
    let onde = usize::try_from(l.dados["pixels"][0].as_u64().unwrap()).unwrap();
    assert_eq!(&f.b[onde..], &[9, 8, 7, 6]);
}

#[test]
fn arquivo_de_ma_fe_e_recusado_sem_gastar_memoria() {
    let bom = ultrassom(&Exame::default(), CRU);
    assert!(le(b"<html>", 3).is_err());
    assert_eq!(
        le(&vec![0; 4096], 512).unwrap_err().0,
        "O arquivo diz que é DICOM, mas não tem o cabeçalho de um."
    );
    // Cortado em qualquer ponto: recusa ou lê, nunca cai.
    for n in 0..bom.len() {
        // Cortado bem entre dois campos parece inteiro, mas sem imagem dentro. O sha256 é quem pega esse.
        if let Ok(l) = le(&bom[..n], 333) {
            assert!(l.dados.get("pixels").is_none(), "aceitou {n} de {}", bom.len());
        }
    }
    // Sequência dentro de sequência, sem fim.
    let mut f = Feito::novo(CRU);
    for _ in 0..10_000 {
        f.cabeca(0x0040_0100, b"SQ", u32::MAX);
        f.marca(0xFFFE_E000, u32::MAX);
    }
    assert_eq!(le(&f.b, 4096).unwrap_err(), TORTO);
    // Diz ter quatro gigas num campo que interessa.
    let mut f = Feito::novo(IMPLICITO);
    f.cabeca(0x0010_0010, b"PN", u32::MAX - 1);
    f.b.extend_from_slice(&[b'A'; 200]);
    let mut l = Leitor::default();
    l.come(&f.b).unwrap();
    assert!(l.buf.capacity() < 1 << 20);
    assert_eq!(l.fecha(offset!(-3)).unwrap_err(), CORTADO);
    // Uma região cheia de campo grande: nada dela fica.
    let mut f = Feito::novo(CRU);
    f.cabeca(0x0018_6011, b"SQ", u32::MAX);
    f.marca(0xFFFE_E000, u32::MAX);
    for n in 0..40 {
        f.cru(0x0018_7000 + 2 * n, b"OB", &vec![0; 60_000]);
    }
    let mut l = Leitor::default();
    l.come(&f.b).unwrap();
    assert_eq!(l.regioes[0].len(), 0);
    // Item que passa do fim da sequência em volta.
    let mut f = Feito::novo(CRU);
    f.cabeca(0x0018_6011, b"SQ", 16);
    f.marca(0xFFFE_E000, 5000);
    assert_eq!(le(&f.b, 100).unwrap_err(), TORTO);
    // Diz ter mil quadros e traz um.
    let b = ultrassom(&Exame::default(), CRU);
    let onde = b.windows(4).position(|w| w == [0x28, 0, 8, 0]).unwrap();
    let mut mil = b;
    mil.splice(onde + 6..onde + 10, *b"\x04\0999 ");
    assert_eq!(le(&mil, 777).unwrap().quadros, 1);
}

#[test]
fn cada_byte_trocado_termina_em_resposta() {
    let bom = ultrassom(&Exame { quadros: 1, ..Exame::default() }, CRU);
    let cabecalho = bom.len() - 48 * 64;
    for i in 132..cabecalho {
        for v in [0, 0x7F, 0xFF] {
            let mut b = bom.clone();
            b[i] = v;
            // Qualquer resposta serve, desde que venha.
            let _ = le(&b, 4096);
        }
    }
}

#[test]
fn letras_do_brasil_nos_dois_alfabetos() {
    assert_eq!(letras("JOÃO".as_bytes(), b"ISO_IR 192"), "JOÃO");
    assert_eq!(letras(b"JO\xC3O", b"ISO_IR 100"), "JOÃO");
    assert_eq!(letras(b"JO\xC3O ", b""), "JOÃO");
    assert_eq!(gente("SOUZA^ANA^DE^DRA").as_deref(), Some("ANA DE SOUZA"));
    assert_eq!(gente("Rex Monteiro").as_deref(), Some("Rex Monteiro"));
    assert_eq!(gente("^"), None);
}

#[test]
fn base64_como_o_navegador_le() {
    for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
        assert_eq!(base64(a.as_bytes()), b);
    }
}
