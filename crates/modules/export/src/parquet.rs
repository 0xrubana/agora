//! Parquet: bilangan sebagai DOUBLE, teks sebagai UTF-8.

use std::sync::Arc;

use agora_iam::common::{Result, internal};
use parquet::basic::{ConvertedType, Repetition, Type as Physical};
use parquet::data_type::{ByteArray, ByteArrayType, DoubleType};
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::types::Type;

use crate::table::{Cell, Table, short_names};

pub fn write(table: &Table) -> Result<Vec<u8>> {
    let names = short_names(table, 128);
    let fields = table.columns.iter().zip(&names).map(|(column, name)| {
        let (kind, converted) = if column.numeric {
            (Physical::DOUBLE, ConvertedType::NONE)
        } else {
            (Physical::BYTE_ARRAY, ConvertedType::UTF8)
        };
        let field = Type::primitive_type_builder(name, kind)
            .with_repetition(Repetition::OPTIONAL)
            .with_converted_type(converted)
            .build();
        field.map(Arc::new).map_err(internal)
    });
    let fields = fields.collect::<Result<Vec<_>>>()?;
    let schema = Type::group_type_builder("agora")
        .with_fields(fields)
        .build()
        .map_err(internal)?;
    let mut out = vec![];
    let mut writer = SerializedFileWriter::new(&mut out, Arc::new(schema), Default::default())
        .map_err(internal)?;
    let mut group = writer.next_row_group().map_err(internal)?;
    for (index, column) in table.columns.iter().enumerate() {
        let mut target = group
            .next_column()
            .map_err(internal)?
            .ok_or_else(|| internal("kolom parquet kurang"))?;
        let cells = || table.rows.iter().map(move |row| &row[index]);
        if column.numeric {
            let value = |c: &Cell| {
                if let Cell::Number(n) = c {
                    Some(*n)
                } else {
                    None
                }
            };
            let levels: Vec<i16> = cells().map(|c| i16::from(value(c).is_some())).collect();
            let values: Vec<f64> = cells().filter_map(value).collect();
            let typed = target.typed::<DoubleType>();
            typed
                .write_batch(&values, Some(&levels), None)
                .map_err(internal)?;
        } else {
            let value = |c: &Cell| {
                if let Cell::Text(t) = c {
                    Some(ByteArray::from(t.as_str()))
                } else {
                    None
                }
            };
            let levels: Vec<i16> = cells()
                .map(|c| i16::from(matches!(c, Cell::Text(_))))
                .collect();
            let values: Vec<ByteArray> = cells().filter_map(value).collect();
            let typed = target.typed::<ByteArrayType>();
            typed
                .write_batch(&values, Some(&levels), None)
                .map_err(internal)?;
        }
        target.close().map_err(internal)?;
    }
    group.close().map_err(internal)?;
    writer.close().map_err(internal)?;
    Ok(out)
}
