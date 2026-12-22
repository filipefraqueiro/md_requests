use std::collections::HashMap;
use std::time::Duration;
use serde::{Deserialize, Deserializer, Serialize};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use std::fs::File;
use std::sync::OnceLock;
use regex::Regex;
use serde_json::{json, Value};
use anyhow::Result;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EndpointDetails {
    pub url_base: String,
    pub auth_key: String,
    pub auth_value: String,
    pub auth_position: String,
    pub endpoint: String,
    #[serde(rename = "method")]
    pub request_method: String,
    pub headers: Option<HashMap<String, String>>,
    #[serde(default, deserialize_with = "de_params")]
    pub params: Option<HashMap<String, String>>,
    // pub params: Option<HashMap<String, Box<RawValue>>>,
    pub body: Option<HashMap<String, Value>>,
}

const TIMEOUT:u64 = 10;

#[derive(Deserialize)]
#[serde(untagged)]
enum Scalar {
    Str(String),
    Int(i64),
    UInt(u64),
    Float(f64),
    Bool(bool),
}

impl Scalar {
    fn into_string(self) -> String {
        match self {
            Scalar::Str(s) => s,
            Scalar::Int(i) => i.to_string(),
            Scalar::UInt(u) => u.to_string(),
            Scalar::Float(f) => f.to_string(),
            Scalar::Bool(b) => b.to_string(),
        }
    }
}

fn de_params<'de, D>(de: D) -> Result<Option<HashMap<String, String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<HashMap<String, Scalar>>::deserialize(de)?;
    Ok(opt.map(|m| m.into_iter().map(|(k, v)| (k, v.into_string())).collect()))
}

pub async fn make_request(mut endpoint_details: EndpointDetails, timeout_: Option<u64>, kargs: &HashMap<String, String>, debug: Option<bool>, return_headers: Option<bool>) -> Result<Value, anyhow::Error> {
    // println!("endpoint_details: {:#?}", endpoint_details);
    let debug = debug.unwrap_or(false);

    let timeout = Duration::from_secs(timeout_.unwrap_or(TIMEOUT));

    // replace with kargs
    endpoint_details.auth_value = format_template(&endpoint_details.auth_value, &kargs);
    endpoint_details.url_base = format_template(&endpoint_details.url_base, &kargs);
    endpoint_details.endpoint = format_template(&endpoint_details.endpoint, &kargs);

    // build url
    let url = format!(
        "{url_base}{endpoint}",
        url_base = endpoint_details.url_base,
        endpoint = endpoint_details.endpoint,
    );
    if debug {
        println!("URL: {:#?}", url);
    }

    let client = reqwest::Client::new();
    
    match &*endpoint_details.auth_position {
        "header" => {
            // println!("header auth position");

            endpoint_details.headers
                .get_or_insert_with(HashMap::new)
                .insert(
                    endpoint_details.auth_key.clone(),
                    endpoint_details.auth_value.clone()
                );
        },
        "bearer" => {
            // println!("bearer auth position");

            endpoint_details.headers
                .get_or_insert_with(HashMap::new)
                .insert(
                    endpoint_details.auth_key.clone(),
                    format!("Bearer {}", endpoint_details.auth_value.clone())
                );
        },
        "basic" => {},
        "digest" => {},
        "parameter" => {
            endpoint_details.params
                .get_or_insert_with(HashMap::new)
                // .insert(endpoint_details.auth_key.clone(), to_raw_value(&endpoint_details.auth_value)?);
                .insert(endpoint_details.auth_key.clone(), endpoint_details.auth_value.clone());
        },
        _ => {
            // println!("Other auth position");
        }
    }

    // force User-Agent Header
    endpoint_details.headers
        .get_or_insert_with(HashMap::new)
        .insert(
            String::from("User-Agent"),
            String::from("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0")
        );
        // force Content-Type Header
        endpoint_details.headers
        .get_or_insert_with(HashMap::new)
        .insert(
            String::from("Content-Type"),
            String::from("application/json")
        );
        
    let mut headers = HeaderMap::new();
            
    if let Some(headers_map) = &endpoint_details.headers {
        for (key, value) in headers_map {
            if let (Ok(name), Ok(val)) = (HeaderName::from_bytes(key.as_bytes()), HeaderValue::from_str(value)) {
                headers.insert(name, val);
            }
        }
    }

    if debug {
        println!("Headers parsed: {:#?}", headers);
    }
    
    let mut params = HashMap::new();
            
    if let Some(params_map) = &endpoint_details.params {
        for (key, value) in params_map {
            let val = format_template(value, &kargs);
            params.insert(key, val);
        }
    }

    // let params = endpoint_details
    //     .params
    //     .as_ref()
    //     .map(|p| format_body(p, &kargs))
    //     .transpose()?;

    if debug {
        println!("Request Parameters: {:#?}", params);
    }

    let body = endpoint_details
        .body
        .as_ref()
        .map(|b| format_body(b, &kargs))
        .transpose()?;
    
    if debug {
        println!("Request Body: {:#?}", body);
    }

    // if debug {
    //     println!("endpoint_details parsed: {:#?}", endpoint_details);
    // }
    
    match &*endpoint_details.request_method {
        "GET" => {
            if debug { println!("GET")};

            let res = client.get(url)
                .timeout(timeout)
                .headers(headers)
                .query(&params)
                .send()
                .await?;

            if debug { println!("{:#?}", res)};

            let status = res.status();
            let resp_headers = res.headers().clone();
            let body = res.text().await?;
            
            if status.is_success() {
                // try to parse as JSON, fall back to wrapping the text
                let json: Value = serde_json::from_str(&body)
                    .unwrap_or_else(|_| serde_json::json!({ "text": body }));
                // println!("{:#?}", json);

                Ok(build_response(json, status, &resp_headers,  return_headers.unwrap_or(false), false))
            }
            else {
                // return Err(anyhow::anyhow!("Request failed [{}]: {}", status, body));
                Ok(build_response(body.into(), status, &resp_headers,  return_headers.unwrap_or(false), true))
            }
        },
        method @ ("POST" | "PUT" | "PATCH") => {
            if debug { println!("{method}") };

            let builder = match method {
                "POST" => client.post(url),
                "PUT" => client.put(url),
                _ => client.patch(url),
            };

            let res = builder
                .timeout(timeout)
                .headers(headers)
                .json(&body)
                .send()
                .await?;
            
            if debug { println!("{:#?}", res)};
            let status = res.status();
            let resp_headers = res.headers().clone();
            let body = res.text().await?;

            if status.is_success() {
                // try to parse as JSON, fall back to wrapping the text
                let json: Value = serde_json::from_str(&body)
                    .unwrap_or_else(|_| serde_json::json!({ "text": body }));
                // println!("{:#?}", json);
                Ok(build_response(json, status, &resp_headers,  return_headers.unwrap_or(false), false))
            }
            else {
                // return Err(anyhow::anyhow!("Request failed [{}]: {}", status, body));
                Ok(build_response(body.into(), status, &resp_headers,  return_headers.unwrap_or(false), true))
            }
        },
        _ => {
            println!("Other method");
            return Err(anyhow::anyhow!("Unsupported method: {}", endpoint_details.request_method));
        }
    }

    // Ok(Value::Null)
}

fn build_response(data: Value, status: reqwest::StatusCode, headers: &HeaderMap, return_headers: bool, return_status: bool) -> Value {
    let mut out = json!({ "data": data });

    if return_headers {
        out["headers"] = json!(headers_to_map(headers));
    }
    if return_status {
        out["status"] = json!(status.as_u16());
    }
    out
}

fn headers_to_map(headers: &HeaderMap) -> HashMap<String, String> {
    headers
        .iter()
        .map(|(k, v)| {
            (
                k.to_string(),
                String::from_utf8_lossy(v.as_bytes()).into_owned(),
            )
        })
        .collect()
}

fn placeholder_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\{(\w+)\}").unwrap())
}

pub fn format_template(template: &str, vars: &HashMap<String, String>) -> String {
    placeholder_regex()
        .replace_all(template, |caps: &regex::Captures| {
            let key = &caps[1];
            match vars.get(key) {
                Some(val) => val.clone(),
                None => {
                    eprintln!("warn: no substitution found for placeholder '{{{}}}'", key);
                    caps[0].to_string()
                }
            }
        })
        .into_owned()
}

fn format_value(v: Value, vars: &HashMap<String, String>) -> Value {
    match v {
        Value::String(s) => Value::String(format_template(&s, vars)),
        Value::Array(a) => Value::Array(a.into_iter().map(|x| format_value(x, vars)).collect()),
        Value::Object(o) => Value::Object(
            o.into_iter().map(|(k, x)| (k, format_value(x, vars))).collect(),
        ),
        other => other,
    }
}

pub fn format_body(body: &HashMap<String, Value>, vars: &HashMap<String, String>) -> Result<HashMap<String, Value>, serde_json::Error> {
    Ok(body.iter()
        .map(|(k, v)| (k.clone(), format_value(v.clone(), vars)))
        .collect())
}

pub fn load_enpoints(filename: &str) -> Result<HashMap<String, EndpointDetails>, Box<dyn std::error::Error>> {
    // let cwd = std::env::current_dir().unwrap_or_default();
    // eprintln!("Attempting to open '{filename}' relative to CWD: {}", cwd.display());

    let reader = File::open(filename)?;
    let endpoints: HashMap<String, EndpointDetails> = serde_json::from_reader(reader)?;
    // println!("{:#?}", endpoints);
    
    Ok(endpoints)
}
