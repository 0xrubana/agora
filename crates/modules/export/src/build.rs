//! Builds tables from approved documents, then packages them.

use std::collections::HashMap;
use std::io::Write;

use agora_form::{Answers, CellValue, Confidentiality, DataType, Form, Variable};
use agora_iam::Cx;
use agora_iam::common::{Result, conflict, internal};
use agora_response::Document;
use uuid::Uuid;
use zip::write::SimpleFileOptions;

use crate::table::{Cell, Column, Table, csv};
use crate::{Format, Level, parquet, spss, stata};

/// Combinations of identifying variables shared by fewer documents than this are blanked.
const MIN_GROUP: usize = 3;

pub struct File {
    pub zip: Vec<u8>,
    pub documents: usize,
    pub suppressed: Option<usize>,
}

fn allowed(variable: &Variable, level: Level) -> bool {
    match variable.confidentiality {
        Some(Confidentiality::Public) => true,
        Some(Confidentiality::Restricted) => level != Level::Public,
        Some(Confidentiality::Confidential) | None => level == Level::Confidential,
    }
}

/// Columns of one variable: its value, and the reason when answered with a special status.
fn columns(form: &Form, index: usize) -> Vec<Column> {
    let variable = &form.model.variables[index];
    let language = &form.model.language;
    let label = variable.label.get(language).cloned().unwrap_or_default();
    let codes: Vec<(i64, String)> = agora_form::code_list(form, index)
        .map(|list| {
            let choices = &form.model.code_lists[list].options;
            let label = |t: &agora_form::Text| t.get(language).cloned().unwrap_or_default();
            choices.iter().map(|p| (p.code, label(&p.label))).collect()
        })
        .unwrap_or_default();
    let mut result = match variable.data_type {
        DataType::Integer | DataType::Decimal | DataType::Reference { .. } => {
            vec![Column::number(&variable.code, &label)]
        }
        DataType::Choice { .. } => vec![Column {
            codes,
            ..Column::number(&variable.code, &label)
        }],
        // One 0/1 column per choice.
        DataType::MultipleChoice { .. } => codes
            .iter()
            .map(|(code, text)| Column {
                codes: vec![(0, "Tidak".into()), (1, "Ya".into())],
                ..Column::number(
                    &format!("{}_{code}", variable.code),
                    &format!("{label}: {text}"),
                )
            })
            .collect(),
        DataType::Location => vec![
            Column::number(
                &format!("{}_lintang", variable.code),
                &format!("{label}: lintang"),
            ),
            Column::number(
                &format!("{}_bujur", variable.code),
                &format!("{label}: bujur"),
            ),
        ],
        _ => vec![Column::text(&variable.code, &label)],
    };
    if !variable.special_statuses.is_empty() {
        result.push(Column::text(
            &format!("{}_status", variable.code),
            &format!("{label}: status khusus"),
        ));
    }
    result
}

fn cells(form: &Form, index: usize, cells: &CellValue) -> Vec<Cell> {
    let variable = &form.model.variables[index];
    let mut result = match (&variable.data_type, cells) {
        (DataType::MultipleChoice { .. }, _) => {
            let list =
                agora_form::code_list(form, index).map(|l| &form.model.code_lists[l].options);
            let choices = list.into_iter().flatten();
            choices
                .map(|p| match cells {
                    CellValue::Multi(codes) => {
                        Cell::Number(f64::from(u8::from(codes.contains(&p.code))))
                    }
                    _ => Cell::Missing,
                })
                .collect()
        }
        (DataType::Location, cells) => ["latitude", "longitude"]
            .map(|key| match cells {
                CellValue::Other(value) => value[key].as_f64().map_or(Cell::Missing, Cell::Number),
                _ => Cell::Missing,
            })
            .to_vec(),
        (_, CellValue::Number(n)) => vec![Cell::Number(*n)],
        (_, CellValue::Row(row)) => vec![Cell::Number(*row as f64)],
        (_, CellValue::Text(text)) => vec![Cell::Text(text.clone())],
        (_, CellValue::Other(value)) => vec![Cell::Text(match value["id"].as_str() {
            Some(id) => id.to_owned(),
            None => value.to_string(),
        })],
        _ => vec![Cell::Missing],
    };
    if !variable.special_statuses.is_empty() {
        result.push(match cells {
            CellValue::Status(status) => Cell::Text(status.clone()),
            _ => Cell::Missing,
        });
    }
    result
}

/// Blanks identifying variables in combinations that are too rare.
fn suppress(rows: &mut [Vec<Cell>], quasi: &[usize]) -> usize {
    let key = |row: &[Cell]| format!("{:?}", quasi.iter().map(|i| &row[*i]).collect::<Vec<_>>());
    let mut groups: HashMap<String, usize> = HashMap::new();
    rows.iter()
        .for_each(|row| *groups.entry(key(row)).or_default() += 1);
    let mut count = 0;
    for row in rows.iter_mut().filter(|row| groups[&key(row)] < MIN_GROUP) {
        quasi.iter().for_each(|i| row[*i] = Cell::Missing);
        count += 1;
    }
    count
}

struct Source<'a> {
    form: &'a Form,
    level: Level,
    /// Document IDs as they appear in the file, per document.
    ids: Vec<String>,
    cells: Vec<Vec<Vec<CellValue>>>,
    docs: &'a [(Document, Answers)],
}

impl Source<'_> {
    fn variables(&self, roster: Option<&str>) -> Vec<usize> {
        let own = |v: &Variable| v.roster.as_deref() == roster && allowed(v, self.level);
        let all = self.form.model.variables.iter().enumerate();
        all.filter(|(_, v)| own(v)).map(|(i, _)| i).collect()
    }

    fn roster(&self, index: usize) -> Table {
        let roster = &self.form.model.roster[index];
        let variables = self.variables(Some(&roster.code));
        let mut columns_ = vec![
            Column::text("id_dokumen", "ID dokumen"),
            Column::number("baris", "Nomor baris"),
        ];
        columns_.extend(variables.iter().flat_map(|v| columns(self.form, *v)));
        let mut rows = vec![];
        for ((doc, cells_), id) in self.docs.iter().zip(&self.cells).zip(&self.ids) {
            let count = doc_rows(&doc.1, &roster.id);
            #[expect(clippy::needless_range_loop, reason = "rows are used in every column")]
            for row in 0..count {
                let mut out = vec![Cell::Text(id.clone()), Cell::Number((row + 1) as f64)];
                out.extend(
                    variables
                        .iter()
                        .flat_map(|v| cells(self.form, *v, &cells_[*v][row])),
                );
                rows.push(out);
            }
        }
        Table {
            name: roster.code.clone(),
            columns: columns_,
            rows,
        }
    }

    /// The data dictionary is built from the variables section of the questionnaire.
    fn dictionary(&self, tables: &[Table]) -> Table {
        let model = &self.form.model;
        let text = |t: Option<&agora_form::Text>| {
            Cell::Text(
                t.and_then(|t| t.get(&model.language))
                    .cloned()
                    .unwrap_or_default(),
            )
        };
        let mut rows = vec![];
        for table in tables {
            for column in &table.columns {
                let base = |v: &&Variable| {
                    column.name == v.code
                        || column
                            .name
                            .strip_prefix(&v.code)
                            .is_some_and(|r| r.starts_with('_'))
                };
                let variable = model
                    .variables
                    .iter()
                    .filter(base)
                    .max_by_key(|v| v.code.len());
                let codes: Vec<String> = column
                    .codes
                    .iter()
                    .map(|(c, l)| format!("{c} = {l}"))
                    .collect();
                rows.push(vec![
                    Cell::Text(table.name.clone()),
                    Cell::Text(column.name.clone()),
                    Cell::Text(column.label.clone()),
                    Cell::Text(if column.numeric { "bilangan" } else { "teks" }.into()),
                    Cell::Text(variable.map(width).unwrap_or_default()),
                    Cell::Text(limit(variable.and_then(|v| v.min))),
                    Cell::Text(limit(variable.and_then(|v| v.max))),
                    Cell::Text(variable.and_then(|v| v.unit.clone()).unwrap_or_default()),
                    Cell::Text(codes.join("; ")),
                    text(variable.and_then(|v| v.concept.as_ref())),
                    Cell::Text(variable.map(|v| v.id.clone()).unwrap_or_default()),
                ]);
            }
        }
        let names = [
            ("tabel", "Tabel"),
            ("kolom", "Kolom"),
            ("label", "Label"),
            ("jenis", "Jenis"),
            ("lebar", "Lebar"),
            ("min", "Minimum"),
            ("maks", "Maksimum"),
            ("satuan", "Satuan"),
            ("kode", "Daftar kode"),
            ("konsep", "Konsep"),
            ("id_variabel", "ID tetap variabel"),
        ];
        Table {
            name: "kamus_data".into(),
            columns: names.iter().map(|(n, l)| Column::text(n, l)).collect(),
            rows,
        }
    }
}

/// Written as in the questionnaire text, for example `8,2`.
fn width(v: &Variable) -> String {
    match (v.width, v.decimals) {
        (Some(width), Some(decimals)) => format!("{width},{decimals}"),
        (Some(width), None) => width.to_string(),
        _ => String::new(),
    }
}

fn limit(n: Option<f64>) -> String {
    n.map(|n| n.to_string()).unwrap_or_default()
}

fn doc_rows(answers: &Answers, roster: &str) -> usize {
    answers.rows.get(roster).map_or(0, Vec::len)
}

pub async fn build(
    cx: &Cx,
    job: Uuid,
    stage: Uuid,
    format: Format,
    level: Level,
    quasi: &[String],
) -> Result<File> {
    let info = agora_campaign::find_stage(cx, stage).await?;
    let (form_id, version) = info.form()?;
    let compiled = agora_questionnaire::compiled(&cx.db, form_id, version).await?;
    let form = &compiled.form;
    let mut docs = agora_response::final_documents(cx, stage).await?;
    if docs.is_empty() {
        return conflict("Belum ada dokumen yang disetujui untuk diekspor.");
    }
    let public = level == Level::Public;
    // Responses that do not match the frame are reported separately through the dihitung column.
    let weights = agora_sample::weights(cx, stage).await?;
    let unit_ids: Vec<Uuid> = docs.iter().filter_map(|(d, _)| d.unit_id).collect();
    let units = agora_listing::open_units(cx, &unit_ids).await?;
    // Pseudonymous IDs differ in every public export, so two files cannot be joined.
    let pseudonym = |id: Uuid| cx.vault.derive("ekspor", &format!("{job}:{id}"), 16);
    if public {
        // The order of the file must not reveal the order of regions either.
        docs.sort_by_key(|(d, _)| pseudonym(d.id));
    }
    let source = Source {
        form,
        level,
        ids: docs
            .iter()
            .map(|(d, _)| {
                if public {
                    pseudonym(d.id)
                } else {
                    d.id.to_string()
                }
            })
            .collect(),
        cells: docs
            .iter()
            .map(|(_, answers)| agora_form::cells(form, answers))
            .collect(),
        docs: &docs,
    };

    let variables = source.variables(None);
    let mut head = vec![
        Column::text("id_dokumen", "ID dokumen"),
        Column::text(
            "wilayah",
            if public {
                "Kode kabupaten/kota"
            } else {
                "Kode wilayah"
            },
        ),
        Column::text("cara_isi", "Cara pengisian"),
        Column::number("dihitung", "Ikut estimasi (1) atau terpisah (0)"),
        Column::number("penimbang", "Penimbang dasar"),
    ];
    if !public {
        head.push(Column::text("kode_unit", "Kode unit"));
    }
    let mut column_of: HashMap<&str, usize> = HashMap::new();
    for v in &variables {
        column_of.insert(&form.model.variables[*v].code, head.len());
        head.extend(columns(form, *v));
    }
    let mut rows = vec![];
    for (((doc, _), cells_), id) in docs.iter().zip(&source.cells).zip(&source.ids) {
        let weight = match doc.unit_id {
            Some(unit) if !weights.is_empty() => weights.get(&unit).copied(),
            // Censuses and surveys without sampling: every document represents itself.
            _ => doc.counted.then_some(1.0),
        };
        let region = if public {
            doc.region_code.get(..4).unwrap_or(&doc.region_code)
        } else {
            &doc.region_code
        };
        let mut row = vec![
            Cell::Text(id.clone()),
            Cell::Text(region.to_owned()),
            Cell::Text(doc.channel.as_str().to_owned()),
            Cell::Number(f64::from(u8::from(doc.counted))),
            weight.map_or(Cell::Missing, Cell::Number),
        ];
        if !public {
            let unit = doc.unit_id.and_then(|u| units.get(&u));
            row.push(unit.map_or(Cell::Missing, |u| Cell::Text(u.code.clone())));
        }
        for v in &variables {
            let empty = CellValue::Empty;
            row.extend(cells(form, *v, cells_[*v].first().unwrap_or(&empty)));
        }
        rows.push(row);
    }
    let mut suppressed = None;
    if public && !quasi.is_empty() {
        // Region is always included, because an attacker almost always knows it.
        let mut indexes = vec![1];
        indexes.extend(quasi.iter().filter_map(|code| column_of.get(code.as_str())));
        suppressed = Some(suppress(&mut rows, &indexes));
    }
    let mut tables = vec![Table {
        name: "dokumen".into(),
        columns: head,
        rows,
    }];
    tables.extend((0..form.model.roster.len()).map(|r| source.roster(r)));
    let dictionary = source.dictionary(&tables);

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let mut add = |name: String, bytes: Vec<u8>| -> Result<()> {
        let options = SimpleFileOptions::default().large_file(bytes.len() > u32::MAX as usize / 2);
        zip.start_file(name, options).map_err(internal)?;
        zip.write_all(&bytes).map_err(internal)
    };
    for table in &tables {
        let (extension, bytes) = match format {
            Format::Csv => ("csv", csv(table)?),
            Format::Parquet => ("parquet", parquet::write(table)?),
            Format::Stata => ("dta", stata::write(table)),
            Format::Spss => ("sav", spss::write(table)),
        };
        add(format!("{}.{extension}", table.name), bytes)?;
    }
    add("kamus_data.csv".into(), csv(&dictionary)?)?;
    let zip = zip.finish().map_err(internal)?.into_inner();
    Ok(File {
        zip,
        documents: docs.len(),
        suppressed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_combinations_are_blanked() {
        let row = |region: &str, age: f64| vec![Cell::Text(region.into()), Cell::Number(age)];
        let mut rows = vec![
            row("31", 20.0),
            row("31", 20.0),
            row("31", 20.0),
            row("31", 91.0),
        ];
        assert_eq!(suppress(&mut rows, &[0, 1]), 1);
        assert_eq!(rows[3], [Cell::Missing, Cell::Missing]);
        assert_eq!(rows[0][1], Cell::Number(20.0));
    }

    /// Writes a sample for other readers to check; see `scripts/check_export.py`.
    #[test]
    fn sample_of_every_format() {
        let table = Table {
            name: "contoh".into(),
            columns: vec![
                Column::text("id", "ID"),
                Column::number("umur", "Umur (tahun)"),
                Column {
                    codes: vec![(1, "Laki-laki".into()), (2, "Perempuan".into())],
                    ..Column::number("jenis_kelamin_anggota_rumah_tangga", "Jenis kelamin")
                },
                Column::text("nama", "Nama é"),
            ],
            rows: vec![
                vec![
                    Cell::Text("a".into()),
                    Cell::Number(31.0),
                    Cell::Number(1.0),
                    Cell::Text("André, \"Budi\"".into()),
                ],
                vec![
                    Cell::Text("b".into()),
                    Cell::Missing,
                    Cell::Number(2.0),
                    Cell::Missing,
                ],
                vec![
                    Cell::Text("c".into()),
                    Cell::Number(0.5),
                    Cell::Missing,
                    Cell::Text("=1+1 teks yang agak panjang".into()),
                ],
            ],
        };
        let files = [
            ("csv", csv(&table).unwrap()),
            ("parquet", parquet::write(&table).unwrap()),
            ("dta", stata::write(&table)),
            ("sav", spss::write(&table)),
        ];
        if let Ok(dir) = std::env::var("AGORA_EXPORT_SAMPLE") {
            for (extension, bytes) in files {
                std::fs::write(format!("{dir}/sample.{extension}"), bytes).unwrap();
            }
        }
    }
}
