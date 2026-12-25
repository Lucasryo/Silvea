"""Extratos fictícios para mostrar a tela Extrato: `python ferramentas/extrato_exemplo.py pasta [dia de hoje]`.

Doze meses de uma clínica inventada, contados até ontem: a conta principal em dois OFX que se sobrepõem, a segunda conta em
CSV e o relatório da maquininha dos dois últimos meses. Banco, pessoa e empresa não existem.
"""

import datetime as d
import random
import sys
from pathlib import Path

GENTE = ["NAIR COELHO", "RUI SAMPAIO", "TERESA NUNES", "BRUNO LACERDA", "ROSA AMARAL", "JOANA TAVARES", "PEDRO VIDAL", "LIVIA MONTEIRO"]
DE_FORA = ["SILAS BRANDT", "OLGA PIRES", "HUGO SERPA", "ALICE VENTURA"]
TAXA = {("Débito", 1): 0.0149, ("Crédito à vista", 1): 0.0299, ("Crédito parcelado", 3): 0.0389}


def util(dia):
    while dia.weekday() > 4:
        dia += d.timedelta(1)
    return dia


def reais(v):
    s = f"{abs(v) / 100:,.2f}".replace(",", "x").replace(".", ",").replace("x", ".")
    return f"-{s}" if v < 0 else s


def ofx(linhas, saldo, conta, de, ate):
    corpo = "".join(
        f"<STMTTRN>\n<TRNTYPE>{'CREDIT' if v > 0 else 'DEBIT'}\n<DTPOSTED>{dia:%Y%m%d}120000[-3:BRT]\n<TRNAMT>{v / 100:.2f}\n<FITID>{n}\n<MEMO>{t}\n</STMTTRN>\n"
        for n, dia, v, t in linhas
        if de <= dia <= ate
    )
    fim = saldo + sum(v for _, dia, v, _ in linhas if dia <= ate)
    return (
        "OFXHEADER:100\nDATA:OFXSGML\nVERSION:102\nSECURITY:NONE\nENCODING:USASCII\nCHARSET:1252\nCOMPRESSION:NONE\n\n<OFX>\n"
        f"<BANKMSGSRSV1><STMTTRNRS><TRNUID>1\n<STMTRS><CURDEF>BRL\n<BANKACCTFROM><BANKID>000<BRANCHID>1<ACCTID>{conta}<ACCTTYPE>CHECKING</BANKACCTFROM>\n"
        f"<BANKTRANLIST>\n<DTSTART>{de:%Y%m%d}\n<DTEND>{ate:%Y%m%d}\n{corpo}</BANKTRANLIST>\n"
        f"<LEDGERBAL><BALAMT>{fim / 100:.2f}<DTASOF>{ate:%Y%m%d}</LEDGERBAL>\n</STMTRS></STMTTRNRS></BANKMSGSRSV1>\n</OFX>\n"
    ).encode("cp1252")


def main():
    pasta = Path(sys.argv[1])
    hoje = d.date.fromisoformat(sys.argv[2]) if len(sys.argv) > 2 else d.date.today()
    pasta.mkdir(parents=True, exist_ok=True)
    r = random.Random(7)
    ontem = hoje - d.timedelta(1)
    meses = []
    m = hoje.replace(day=1)
    for _ in range(12):
        meses.insert(0, m)
        m = (m - d.timedelta(1)).replace(day=1)

    conta, outra, vendas = [], [], []
    for i, mes in enumerate(meses):
        em = lambda n: util(mes.replace(day=min(n, 28)))
        conta += [
            (em(5), -480_000, "PAGTO BOLETO IMOBILIARIA JARDIM"),
            (em(5), -612_000 - 9_000 * (i // 4), "FOLHA DE PAGAMENTO FUNCIONARIOS"),
            (em(10), -r.randrange(41_000, 68_000), "DEB AUT ENERGIA ELETRICA"),
            (em(12), -r.randrange(9_000, 13_000), "DEB AUT AGUA E ESGOTO"),
            (em(15), -14_990, "PAGTO BOLETO INTERNET FIBRA"),
            (em(20), -r.randrange(88_000, 120_000), "PAGTO SIMPLES NACIONAL"),
            (em(8), -r.randrange(60_000, 190_000), "PIX ENVIADO DISTRIBUIDORA AURORA"),
            (em(22), -39_900, "PAGTO BOLETO AGENCIA LUME"),
            (em(1), -5_900, "TARIFA PACOTE DE SERVICOS"),
            (em(26), -300_000, "TRANSF PARA CONTA PROPRIA"),
            (em(18), r.randrange(260_000, 420_000), "TED RECEBIDA CEDRO SAUDE CONVENIO"),
        ]
        outra += [(em(26), 300_000, "TRANSF RECEBIDA CONTA PROPRIA"), (em(28), r.randrange(1_800, 2_900), "RENDIMENTO APLICACAO"), (em(6), -18_900, "ASSINATURA SISTEMA DE GESTAO")]
        for _ in range(24 + i):
            conta.append((mes + d.timedelta(r.randrange(27)), r.choice([25_000, 32_000, 40_000, 18_000]), f"PIX RECEBIDO {r.choice(GENTE)}"))
        for _ in range(3):
            conta.append((mes + d.timedelta(r.randrange(27)), r.choice([25_000, 32_000]), f"PIX RECEBIDO {r.choice(DE_FORA)}"))
        for dia in (mes + d.timedelta(n) for n in range(28)):
            if dia.weekday() > 4 or i < 10:
                continue
            for _ in range(r.randrange(1, 4)):
                (forma, vezes) = r.choice(list(TAXA))
                bruto = r.choice([25_000, 32_000, 40_000, 90_000])
                taxa = TAXA[forma, vezes] + (0.007 if forma == "Crédito parcelado" and i == 11 and dia.day > 8 else 0)
                vendas.append((dia, util(dia + d.timedelta(1)), forma, vezes, bruto, round(bruto * taxa)))
        if i < 10:
            for n in range(2, 28, 3):
                conta.append((em(n), r.randrange(60_000, 160_000), "CREDITO VENDAS CARTAO"))
    vendas = [v for v in vendas if v[0] <= ontem]
    por_dia = {}
    for _, cai, _, _, bruto, taxa in vendas:
        por_dia[cai] = por_dia.get(cai, 0) + bruto - taxa
    conta += [(dia, v, "CREDITO VENDAS CARTAO") for dia, v in por_dia.items()]

    def numera(v, letra):
        v = sorted((x for x in v if x[0] <= ontem), key=lambda x: (x[0], x[2], x[1]))
        return [(f"{letra}{n:05}", *x) for n, x in enumerate(v)]

    conta, outra = numera(conta, "A"), numera(outra, "B")
    meio = meses[7]
    (pasta / "extrato 1.ofx").write_bytes(ofx(conta, 1_850_000, "10001", meses[0], meio + d.timedelta(20)))
    (pasta / "extrato 2.ofx").write_bytes(ofx(conta, 1_850_000, "10001", meio, ontem))
    saldo, linhas = 900_000, ["Conta;20002-1", "", "Data;Histórico;Valor (R$);Saldo (R$)"]
    for _, dia, v, t in outra:
        saldo += v
        linhas.append(f"{dia:%d/%m/%Y};{t};{reais(v)};{reais(saldo)}")
    (pasta / "extrato conta 2.csv").write_bytes("\r\n".join(linhas).encode("cp1252"))
    linhas = ["Relatório de vendas", "Data da venda;Previsão de recebimento;Modalidade;Parcelas;Valor bruto;Valor da taxa;Valor líquido;Status"]
    for dia, cai, forma, vezes, bruto, taxa in vendas:
        linhas.append(f"{dia:%d/%m/%Y};{cai:%d/%m/%Y};{forma};{vezes};{reais(bruto)};{reais(taxa)};{reais(bruto - taxa)};Aprovada")
    (pasta / "vendas da maquininha.csv").write_text("\n".join(linhas), encoding="utf-8")
    print(f"{len(conta) + len(outra)} linhas de extrato e {len(vendas)} vendas em {pasta}")


main()
