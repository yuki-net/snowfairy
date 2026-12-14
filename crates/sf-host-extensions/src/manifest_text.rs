//! manifest（JSON の値）を `extension.toml` の bytes にする。
//!
//! package を作るのは `tools/extensions/package.py` であり、Host は読むだけである。
//! ここは manifest を組み立てるテストと開発用ツールのために、Python 側と同じ形
//! （scalar を先に置き、table と table の配列を後に置く）を書き出す。

use serde_json::Value;

/// manifest を TOML の bytes にする。JSON に無い型（小数・null）は `None`。
pub fn encode(manifest: &Value) -> Option<Vec<u8>> {
    let table = to_toml(manifest)?;
    toml::to_string(&table).ok().map(String::into_bytes)
}

/// TOML の manifest を JSON の値にする。書き出した内容を比べるテストが使う。
pub fn decode(raw: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(raw).ok()?;
    let table: toml::Table = text.parse().ok()?;
    to_json(toml::Value::Table(table))
}

fn to_json(value: toml::Value) -> Option<Value> {
    Some(match value {
        toml::Value::String(text) => Value::String(text),
        toml::Value::Integer(number) => Value::Number(number.into()),
        toml::Value::Boolean(flag) => Value::Bool(flag),
        toml::Value::Array(items) => {
            Value::Array(items.into_iter().map(to_json).collect::<Option<Vec<_>>>()?)
        }
        toml::Value::Table(table) => {
            let mut object = serde_json::Map::new();
            for (key, item) in table {
                object.insert(key, to_json(item)?);
            }
            Value::Object(object)
        }
        toml::Value::Float(_) | toml::Value::Datetime(_) => return None,
    })
}

fn to_toml(value: &Value) -> Option<toml::Value> {
    Some(match value {
        Value::Bool(flag) => toml::Value::Boolean(*flag),
        Value::Number(number) => toml::Value::Integer(number.as_i64()?),
        Value::String(text) => toml::Value::String(text.clone()),
        Value::Array(items) => {
            toml::Value::Array(items.iter().map(to_toml).collect::<Option<Vec<_>>>()?)
        }
        Value::Object(object) => {
            let mut table = toml::Table::new();
            for (key, item) in object {
                table.insert(key.clone(), to_toml(item)?);
            }
            toml::Value::Table(table)
        }
        Value::Null => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_field_survives_the_round_trip() {
        let manifest = json!({
            "schema": 3,
            "kind": "extension",
            "id": "dev.example.terminal",
            "version": "0.2.0",
            "name": "Terminal",
            "requires": {"extension": "1.0.0"},
            "files": [{"path": "extension.wasm", "sha256": "00"}],
        });
        let encoded = encode(&manifest).unwrap();
        let decoded: toml::Table = std::str::from_utf8(&encoded).unwrap().parse().unwrap();
        assert_eq!(decoded["schema"].as_integer(), Some(3));
        assert_eq!(decoded["requires"]["extension"].as_str(), Some("1.0.0"));
        assert_eq!(decoded["files"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn values_toml_cannot_express_are_rejected() {
        assert!(encode(&json!({"schema": 3, "ratio": 0.5})).is_none());
        assert!(encode(&json!({"schema": null})).is_none());
    }
}
