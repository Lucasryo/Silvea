//! Cadeia inventada para teste: raiz, autoridade, pessoa com CPF inventado e empresa com CNPJ inventado. Feita na
//! hora pelo `openssl` da máquina, numa pasta que some no fim. Nada disto vai para o repositório nem para o programa.
#![allow(clippy::unwrap_used, clippy::panic, missing_docs)]

use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

pub const SENHA: &str = "senha do arquivo";
pub const CPF: &str = "11144477735";
pub const CNPJ: &str = "12345678000195";

pub struct Cadeia {
    pub raiz_pem: String,
    /// Protegido com AES-256, como se faz hoje.
    pub pessoa: Vec<u8>,
    /// Protegido com RC2 de 40 bits e 3DES, como faziam as emissoras.
    pub pessoa_antigo: Vec<u8>,
    /// Chave de 4096 bits.
    pub pessoa_4096: Vec<u8>,
    pub empresa: Vec<u8>,
    pub vencido: Vec<u8>,
    /// De uma raiz que ninguém conhece.
    pub de_fora: Vec<u8>,
    /// Chave de curva elíptica.
    pub curva: Vec<u8>,
    /// Da autoridade certa, mas o certificado não é de quem assina: só cifra, é autoridade, ou exige o que não conhecemos.
    pub nao_assinam: Vec<Vec<u8>>,
    /// Com o nome certo e a cadeia errada: autoridade falsa, vencida, ou uma pessoa fazendo papel de autoridade.
    pub mal_emitidos: Vec<Vec<u8>>,
}

fn openssl(pasta: &PathBuf, args: &str) {
    // Aspas simples juntam o que tem espaço.
    let mut lista = vec![];
    for (i, p) in args.split('\'').enumerate() {
        if i % 2 == 1 {
            lista.push(p.to_owned())
        } else {
            lista.extend(p.split_whitespace().map(str::to_owned))
        }
    }
    let s = Command::new("openssl").args(&lista).current_dir(pasta).output().unwrap();
    assert!(s.status.success(), "openssl {args}\n{}", String::from_utf8_lossy(&s.stderr));
}

const CONFIGURA: &str = "
[req]
distinguished_name = dn
[dn]
[ca]
basicConstraints = critical, CA:true
keyUsage = critical, keyCertSign, cRLSign
subjectKeyIdentifier = hash
[pessoa]
basicConstraints = CA:false
keyUsage = critical, digitalSignature, nonRepudiation, keyEncipherment
extendedKeyUsage = clientAuth, emailProtection
subjectAltName = @nome_pessoa
[nome_pessoa]
otherName.1 = 2.16.76.1.3.1;OCT:1203196811144477735000000000000000000000000000
otherName.2 = 2.16.76.1.3.6;OCT:000000000000
email.1 = pessoa@exemplo.invalid
[so_cifra]
basicConstraints = CA:false
keyUsage = critical, keyEncipherment
[ca_que_assina]
basicConstraints = critical, CA:true
keyUsage = critical, digitalSignature, keyCertSign
[estranha]
basicConstraints = CA:false
keyUsage = critical, digitalSignature
1.2.3.4.5 = critical, DER:0500
[empresa]
basicConstraints = CA:false
keyUsage = critical, digitalSignature, nonRepudiation, keyEncipherment
subjectAltName = @nome_empresa
[nome_empresa]
otherName.1 = 2.16.76.1.3.3;OCT:12345678000195
otherName.2 = 2.16.76.1.3.2;OCT:SOFIA LINS
";

fn faz() -> Cadeia {
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let pasta = std::env::temp_dir().join(format!("silvea-cadeia-{}-{agora}", std::process::id()));
    fs::create_dir_all(&pasta).unwrap();
    fs::write(pasta.join("c.cnf"), CONFIGURA).unwrap();
    let p = &pasta;
    for raiz in ["raiz", "fora"] {
        openssl(
            p,
            &format!(
                "req -x509 -newkey rsa:2048 -nodes -sha512 -config c.cnf -extensions ca -days 3650 -subj '/C=BR/O=Teste/CN=AC Raiz Inventada {raiz}' -keyout {raiz}.key -out {raiz}.pem"
            ),
        );
    }
    let assina = |nome: &str, chave: &str, titular: &str, ext: &str, pai: &str, dias: &str| {
        openssl(
            p,
            &format!(
                "req -new {chave} -nodes -config c.cnf -utf8 -subj '{titular}' -keyout {nome}.key -out {nome}.csr"
            ),
        );
        openssl(
            p,
            &format!(
                "x509 -req -in {nome}.csr -CA {pai}.pem -CAkey {pai}.key -CAcreateserial -sha256 {dias} -extfile c.cnf -extensions {ext} -out {nome}.pem"
            ),
        );
    };
    let rsa = "-newkey rsa:2048";
    let marina = "/C=BR/O=ICP-Teste/CN=MARINA FALCÃO:11144477735";
    assina("ac", rsa, "/C=BR/O=Teste/CN=AC Inventada para Teste", "ca", "raiz", "-days 3000");
    assina("pessoa", rsa, marina, "pessoa", "ac", "-days 365");
    assina("p4096", "-newkey rsa:4096", marina, "pessoa", "ac", "-days 365");
    assina("curva", "-newkey ec -pkeyopt ec_paramgen_curve:P-256", marina, "pessoa", "ac", "-days 365");
    assina(
        "empresa",
        rsa,
        "/C=BR/O=ICP-Teste/CN=LUMIAR CLINICA LTDA:12345678000195",
        "empresa",
        "ac",
        "-days 365",
    );
    assina("fora1", rsa, marina, "pessoa", "fora", "-days 365");
    // O `openssl x509` desta versão não assina para trás: dias negativos dão um certificado já vencido.
    assina("vencido", rsa, marina, "pessoa", "ac", "-days -1");
    // Daqui para baixo a chave é a da pessoa: criar outra custa tempo e não muda o que se confere.
    let ja = "-key pessoa.key";
    for ext in ["so_cifra", "ca_que_assina", "estranha"] {
        assina(ext, ja, marina, ext, "ac", "-days 365");
    }
    let ac = "/C=BR/O=Teste/CN=AC Inventada para Teste";
    assina("ac_falsa", ja, ac, "ca", "fora", "-days 3000");
    assina("ac_vencida", ja, "/C=BR/O=Teste/CN=AC Vencida para Teste", "ca", "raiz", "-days -1");
    for pai in ["ac_falsa", "ac_vencida", "pessoa"] {
        assina(&format!("por_{pai}"), ja, marina, "pessoa", pai, "-days 365");
    }
    fs::write(
        p.join("cadeia.pem"),
        fs::read_to_string(p.join("ac.pem")).unwrap() + &fs::read_to_string(p.join("raiz.pem")).unwrap(),
    )
    .unwrap();
    let pfx = |nome: &str, sai: &str, jeito: &str| {
        openssl(
            p,
            &format!(
                "pkcs12 -export -in {nome}.pem -inkey {nome}.key -certfile cadeia.pem {jeito} -passout 'pass:{SENHA}' -out {sai}.pfx"
            ),
        );
        fs::read(p.join(format!("{sai}.pfx"))).unwrap()
    };
    // Os que vão junto no arquivo, para a recusa ser pela regra e não por faltar um deles.
    let com = |nome: &str, mais: &str| {
        let junto = ["ac", "raiz", mais].map(|n| fs::read_to_string(p.join(format!("{n}.pem"))).unwrap());
        fs::write(p.join("mais.pem"), junto.concat()).unwrap();
        openssl(
            p,
            &format!(
                "pkcs12 -export -in {nome}.pem -inkey pessoa.key -certfile mais.pem -passout 'pass:{SENHA}' -out {nome}.pfx"
            ),
        );
        fs::read(p.join(format!("{nome}.pfx"))).unwrap()
    };
    let c = Cadeia {
        raiz_pem: fs::read_to_string(p.join("raiz.pem")).unwrap(),
        pessoa: pfx("pessoa", "pessoa", ""),
        pessoa_antigo: pfx("pessoa", "antigo", "-legacy"),
        pessoa_4096: pfx("p4096", "p4096", ""),
        empresa: pfx("empresa", "empresa", ""),
        vencido: pfx("vencido", "vencido", ""),
        de_fora: pfx("fora1", "fora1", ""),
        curva: pfx("curva", "curva", ""),
        nao_assinam: ["so_cifra", "ca_que_assina", "estranha"].map(|n| pfx(n, n, "")).into(),
        // A falsa não vai junto: quem confere acha a certa pelo nome, e a conta não fecha.
        mal_emitidos: vec![
            pfx("por_ac_falsa", "por_ac_falsa", ""),
            com("por_ac_vencida", "ac_vencida"),
            com("por_pessoa", "pessoa"),
        ],
    };
    fs::remove_dir_all(&pasta).unwrap();
    c
}

/// A mesma para o processo todo, já aceita como raiz.
pub fn cadeia() -> &'static Cadeia {
    static C: OnceLock<Cadeia> = OnceLock::new();
    C.get_or_init(|| {
        let c = faz();
        crate::aceita_raiz_de_teste(&c.raiz_pem);
        c
    })
}
