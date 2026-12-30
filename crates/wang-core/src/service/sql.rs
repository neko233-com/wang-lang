use super::*;
use rusqlite::{
    params_from_iter,
    types::{Value, ValueRef},
    Connection,
};
#[path = "sql_backup.rs"]
mod backup;
static DB: Mutex<Option<Connection>> = Mutex::new(None);
pub fn io(op: &str, d: &V) -> Result<V> {
    let mut lock = DB.lock().unwrap();
    if op == "open" {
        *lock = Some(Connection::open(s(d))?);
        return Ok(json!(true));
    }
    if op == "backup" {
        backup::existing_database(Path::new(s(&d["key"])), Path::new(s(&d["value"])))?;
        return Ok(json!(true));
    }
    let conn = lock.as_mut().ok_or("not open")?;
    if op == "schema" {
        conn.execute_batch(s(d))?;
        return Ok(json!(true));
    }
    if op == "migration" {
        if conn.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))? == 0 {
            let tx = conn.transaction()?;
            tx.execute_batch(s(d))?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        }
        return Ok(json!(true));
    }
    let mut st = conn.prepare_cached(s(&d["sql"]))?;
    let args = d["args"].as_array().ok_or("args")?.iter().map(|v| match v {
        V::String(x) => Value::Text(x.clone()),
        V::Number(n) => n
            .as_i64()
            .map(Value::Integer)
            .unwrap_or_else(|| Value::Real(n.as_f64().unwrap())),
        V::Bool(b) => Value::Integer(*b as i64),
        _ => Value::Null,
    });
    let names = st
        .column_names()
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut cursor = st.query(params_from_iter(args))?;
    let mut records = vec![];
    while let Some(row) = cursor.next()? {
        let mut obj = json!({});
        for (i, name) in names.iter().enumerate() {
            obj[name] = match row.get_ref(i)? {
                ValueRef::Text(t)
                    if d["json"]
                        .as_array()
                        .is_some_and(|cols| cols.iter().any(|x| x == name)) =>
                {
                    serde_json::from_slice(t)?
                }
                ValueRef::Text(t) => json!(std::str::from_utf8(t)?),
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(n) => json!(n),
                _ => V::Null,
            };
        }
        records.push(obj)
    }
    Ok(V::Array(records))
}
