"""Reads the sample export with pandas and pyreadstat, then compares its contents.

    AGORA_EXPORT_SAMPLE=<folder> cargo test -p agora-export sample_of_every_format
    pip install pandas pyarrow pyreadstat
    python scripts/check_export.py <folder>
"""

import math
import sys

import pandas as pd
import pyreadstat

folder = sys.argv[1]
LONG = "jenis_kelamin_anggota_rumah_tangga"


def check(df, name, sex, formula="=1+1 teks yang agak panjang"):
    rows = df.to_dict("records")
    assert [r["id"] for r in rows] == ["a", "b", "c"], (name, rows)
    assert rows[0]["umur"] == 31 and math.isnan(rows[1]["umur"]) and rows[2]["umur"] == 0.5, name
    assert rows[0][sex] == 1 and rows[1][sex] == 2 and math.isnan(rows[2][sex]), name
    assert rows[0]["nama"] == 'André, "Budi"' and rows[2]["nama"] == formula, (name, rows)
    print(name, "matches")


check(pd.read_csv(f"{folder}/sample.csv", encoding="utf-8-sig"), "csv", LONG, "'=1+1 teks yang agak panjang")
check(pd.read_parquet(f"{folder}/sample.parquet"), "parquet", LONG)
check(pd.read_stata(f"{folder}/sample.dta", convert_categoricals=False), "stata (pandas)", LONG[:32])
with pd.io.stata.StataReader(f"{folder}/sample.dta") as reader:
    reader.read()
    assert reader.value_labels()[LONG[:32]] == {1: "Laki-laki", 2: "Perempuan"}
    assert reader.variable_labels()["nama"] == "Nama é"
df, meta = pyreadstat.read_dta(f"{folder}/sample.dta")
check(df, "stata (pyreadstat)", LONG[:32])
df, meta = pyreadstat.read_sav(f"{folder}/sample.sav")
check(df, "spss", LONG)
assert meta.variable_value_labels[LONG] == {1.0: "Laki-laki", 2.0: "Perempuan"}, meta.variable_value_labels
assert meta.column_names_to_labels["nama"] == "Nama é"
