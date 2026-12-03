use super::{database_error, invalid, Result};
use diesel::{
    connection::SimpleConnection,
    prelude::*,
    sql_types::{BigInt, Binary, Integer, Text},
};
use serde_json::Value;

#[derive(QueryableByName)]
pub(super) struct Json {
    #[diesel(sql_type = Text)]
    pub value: String,
}
#[derive(QueryableByName)]
pub(super) struct Count {
    #[diesel(sql_type = BigInt)]
    pub value: i64,
}
#[derive(QueryableByName)]
struct Table {
    #[diesel(sql_type = Text)]
    name: String,
    #[diesel(sql_type = Integer)]
    wr: i32,
}
#[derive(QueryableByName)]
struct Column {
    #[diesel(sql_type = Text)]
    name: String,
    #[diesel(sql_type = Text)]
    kind: String,
    #[diesel(sql_type = Integer)]
    pk: i32,
}

pub(super) struct Layout {
    pub name: String,
    columns: Vec<Column>,
    keys: Vec<usize>,
    pub blobs: Vec<usize>,
}

impl Layout {
    pub fn all(reference: &mut SqliteConnection) -> Result<Vec<Self>> {
        // This connection has only ever executed the program's embedded schema.
        let tables = diesel::sql_query("SELECT name, wr FROM pragma_table_list WHERE schema='main' AND type='table' AND name NOT GLOB 'sqlite_*' AND name NOT IN ('__diesel_schema_migrations','local_retention_history') ORDER BY name")
            .load::<Table>(reference).map_err(database_error)?;
        tables
            .into_iter()
            .map(|table| {
                let mut columns = diesel::sql_query(
                    "SELECT name,type AS kind,pk FROM pragma_table_info(?) ORDER BY cid",
                )
                .bind::<Text, _>(&table.name)
                .load::<Column>(reference)
                .map_err(database_error)?;
                let keys = if table.wr == 0 {
                    // INTEGER PRIMARY KEY aliases the storage key already.
                    if let Some(i) = columns
                        .iter()
                        .position(|c| c.kind == "INTEGER" && c.pk == 1)
                        .filter(|_| columns.iter().filter(|c| c.pk != 0).count() == 1)
                    {
                        vec![i]
                    } else {
                        columns.insert(
                            0,
                            Column {
                                name: "rowid".into(),
                                kind: "INTEGER".into(),
                                pk: 0,
                            },
                        );
                        vec![0]
                    }
                } else {
                    let mut keys = columns
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| c.pk != 0)
                        .collect::<Vec<_>>();
                    keys.sort_by_key(|(_, c)| c.pk);
                    keys.into_iter().map(|(i, _)| i).collect()
                };
                let blobs = columns
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.kind == "BLOB")
                    .map(|(i, _)| i)
                    .collect();
                Ok(Self {
                    name: table.name,
                    columns,
                    keys,
                    blobs,
                })
            })
            .collect()
    }
    pub fn names(&self) -> Vec<&str> {
        self.columns.iter().map(|c| c.name.as_str()).collect()
    }
    fn key_names(&self) -> String {
        self.keys
            .iter()
            .map(|i| self.columns[*i].name.as_str())
            .collect::<Vec<_>>()
            .join(",")
    }
    fn key_values(&self) -> String {
        (0..self.keys.len())
            .map(|i| format!("json_extract(?1,'$[{i}]')"))
            .collect::<Vec<_>>()
            .join(",")
    }
    fn cursor(&self, row: &[Value]) -> Result<String> {
        serde_json::to_string(&self.keys.iter().map(|i| &row[*i]).collect::<Vec<_>>())
            .map_err(|_| invalid())
    }
    pub fn pages(
        &self,
        c: &mut SqliteConnection,
        mut use_page: impl FnMut(&mut SqliteConnection, Vec<Vec<Value>>) -> Result<()>,
    ) -> Result<()> {
        let expressions = self
            .columns
            .iter()
            .map(|c| {
                if c.kind == "BLOB" {
                    "NULL"
                } else {
                    c.name.as_str()
                }
            })
            .collect::<Vec<_>>()
            .join(",");
        let key = self.key_names();
        let select = format!(
            "SELECT json_array({expressions}) AS value FROM {}",
            self.name
        );
        let first = format!("{select} ORDER BY {key} LIMIT {}", super::PAGE_ROWS);
        let next = format!(
            "{select} WHERE ({key}) > ({}) ORDER BY {key} LIMIT {}",
            self.key_values(),
            super::PAGE_ROWS
        );
        let mut cursor: Option<String> = None;
        loop {
            let query = if let Some(after) = cursor.take() {
                diesel::sql_query(&next).into_boxed().bind::<Text, _>(after)
            } else {
                diesel::sql_query(&first).into_boxed()
            };
            // Release the statement before loading BLOBs through the same connection.
            // Cap the working set independently of how long individual notes are.
            let mut rows: Vec<Vec<Value>> = Vec::new();
            let mut bytes = 0usize;
            for item in query
                .load_iter::<Json, diesel::connection::DefaultLoadingMode>(c)
                .map_err(database_error)?
            {
                let item = item.map_err(database_error)?.value;
                bytes += item.len();
                rows.push(serde_json::from_str(&item).map_err(|_| invalid())?);
                if bytes >= 1 << 20 {
                    break;
                }
            }
            let Some(last) = rows.last() else {
                break;
            };
            cursor = Some(self.cursor(last)?);
            use_page(c, rows)?;
        }
        Ok(())
    }
    pub fn blob(&self, c: &mut SqliteConnection, row: &[Value], column: usize) -> Result<Vec<u8>> {
        #[derive(QueryableByName)]
        struct Blob {
            #[diesel(sql_type = Binary)]
            bytes: Vec<u8>,
        }
        let query = format!(
            "SELECT {} AS bytes FROM {} WHERE ({}) = ({})",
            self.columns[column].name,
            self.name,
            self.key_names(),
            self.key_values()
        );
        let serialized = self.cursor(row)?;
        Ok(diesel::sql_query(query)
            .bind::<Text, _>(serialized)
            .get_result::<Blob>(c)
            .map_err(database_error)?
            .bytes)
    }
    pub fn insert(
        &self,
        c: &mut SqliteConnection,
        row: &[Value],
        bytes: Vec<Vec<u8>>,
    ) -> Result<()> {
        if row.len() != self.columns.len() || bytes.len() != self.blobs.len() {
            return Err(invalid());
        }
        let mut bind = 1;
        let mut expressions = Vec::new();
        for (i, (column, value)) in self.columns.iter().zip(row).enumerate() {
            if column.kind == "BLOB" {
                bind += 1;
                expressions.push(format!("?{bind}"));
                continue;
            }
            let valid = match column.kind.as_str() {
                "BOOLEAN" => matches!(value.as_i64(), Some(0 | 1)),
                "INTEGER" | "BIGINT" => value.is_i64(),
                "TEXT" => value.is_string(),
                _ => false,
            };
            if !valid && (!value.is_null() || self.keys.contains(&i)) {
                return Err(invalid());
            }
            expressions.push(format!("json_extract(?1,'$[{i}]')"));
        }
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({})",
            self.name,
            self.names().join(","),
            expressions.join(",")
        );
        let mut query = diesel::sql_query(sql)
            .into_boxed()
            .bind::<Text, _>(serde_json::to_string(row).map_err(|_| invalid())?);
        for value in bytes {
            query = query.bind::<Binary, _>(value);
        }
        query.execute(c).map_err(|_| invalid())?;
        Ok(())
    }
}

#[derive(QueryableByName)]
struct Trigger {
    #[diesel(sql_type = Text)]
    name: String,
    #[diesel(sql_type = Text)]
    sql: String,
}

/// Names and trigger bodies originate solely from locally embedded migrations.
pub(super) struct Schema {
    pub tables: Vec<Layout>,
    triggers: Vec<Trigger>,
}
impl Schema {
    pub fn trusted(c: &mut SqliteConnection) -> Result<Self> {
        Ok(Self {
            tables: Layout::all(c)?,
            triggers: diesel::sql_query(
                "SELECT name,sql FROM sqlite_schema WHERE type='trigger' ORDER BY name",
            )
            .load::<Trigger>(c)
            .map_err(database_error)?,
        })
    }
    pub fn clear(&self, c: &mut SqliteConnection) -> Result<()> {
        c.batch_execute("PRAGMA defer_foreign_keys=ON")
            .map_err(database_error)?;
        for trigger in &self.triggers {
            c.batch_execute(&format!("DROP TRIGGER {}", trigger.name))
                .map_err(database_error)?;
        }
        for table in &self.tables {
            c.batch_execute(&format!("DELETE FROM {}", table.name))
                .map_err(database_error)?;
        }
        Ok(())
    }
    pub fn restore_triggers(&self, c: &mut SqliteConnection) -> Result<()> {
        for trigger in &self.triggers {
            c.batch_execute(&trigger.sql).map_err(database_error)?;
        }
        Ok(())
    }
}
