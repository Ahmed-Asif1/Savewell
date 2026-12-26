//! Pure-Rust YAML 1.2 codec (`yaml-rust2`) for game saves & mod configs
//! (Barotrauma, Project Zomboid, Space Haven, Unity YAML, indie titles).

use crate::error::{Result, SavewellError};
use serde_json::{Map, Value};
use yaml_rust2::{Yaml, YamlEmitter, YamlLoader};

pub fn parse_yaml_to_json(text: &str) -> Result<Value> {
    let docs = YamlLoader::load_from_str(text)
        .map_err(|e| SavewellError::Parse(format!("YAML parse error: {e}")))?;
    let first = docs
        .into_iter()
        .next()
        .ok_or_else(|| SavewellError::Parse("YAML document is empty".into()))?;
    Ok(yaml_to_json(first))
}

pub fn encode_json_to_yaml(value: &Value) -> Result<String> {
    let y = json_to_yaml(value);
    let mut out = String::new();
    let mut emitter = YamlEmitter::new(&mut out);
    emitter
        .dump(&y)
        .map_err(|e| SavewellError::Serialize(format!("YAML emit error: {e}")))?;
    Ok(out)
}

fn yaml_to_json(y: Yaml) -> Value {
    match y {
        Yaml::Real(s) => s
            .parse::<serde_json::Number>()
            .map(Value::Number)
            .unwrap_or(Value::String(s)),
        Yaml::Integer(i) => Value::Number(i.into()),
        Yaml::String(s) => Value::String(s),
        Yaml::Boolean(b) => Value::Bool(b),
        Yaml::Array(arr) => Value::Array(arr.into_iter().map(yaml_to_json).collect()),
        Yaml::Hash(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                let key = match k {
                    Yaml::String(s) => s,
                    Yaml::Integer(i) => i.to_string(),
                    Yaml::Boolean(b) => b.to_string(),
                    other => format!("{other:?}"),
                };
                out.insert(key, yaml_to_json(v));
            }
            Value::Object(out)
        }
        Yaml::Null | Yaml::BadValue | Yaml::Alias(_) => Value::Null,
    }
}

fn json_to_yaml(v: &Value) -> Yaml {
    match v {
        Value::Null => Yaml::Null,
        Value::Bool(b) => Yaml::Boolean(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Yaml::Integer(i)
            } else {
                Yaml::Real(n.to_string())
            }
        }
        Value::String(s) => Yaml::String(s.clone()),
        Value::Array(arr) => Yaml::Array(arr.iter().map(json_to_yaml).collect()),
        Value::Object(map) => {
            let mut h = yaml_rust2::yaml::Hash::new();
            for (k, val) in map {
                h.insert(Yaml::String(k.clone()), json_to_yaml(val));
            }
            Yaml::Hash(h)
        }
    }
}
