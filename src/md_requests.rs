use std::collections::HashMap;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use std::fs::File;
use std::sync::OnceLock;
use regex::Regex;
use serde_json::{Value};
use serde_json::value::RawValue;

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
    pub params: Option<HashMap<String, String>>,
    // pub body: Option<HashMap<String, Value>>,
    pub body: Option<HashMap<String, Box<RawValue>>>,
}

const TIMEOUT:u64 = 10;

pub async fn make_request(mut endpoint_details: EndpointDetails, timeout_: Option<u64>, kargs: &HashMap<String, String>, debug: Option<bool>) -> Result<Value, anyhow::Error> {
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
    // println!("url: {}", url);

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
                .insert(
                    endpoint_details.auth_key.clone(),
                    endpoint_details.auth_value.clone()
                );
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
    
    let mut params = HashMap::new();
            
    if let Some(params_map) = &endpoint_details.params {
        for (key, value) in params_map {
            let val = format_template(value, &kargs);
            params.insert(key, val);
        }
    }


    println!("body: {:#?}", endpoint_details.body);

    // let mut body = HashMap::new();
            
    // if let Some(body_map) = &endpoint_details.body {
    //     for (key, value) in body_map {
    //         let val = format_template(value, &kargs);
    //         body.insert(key, val);
    //     }
    // }

    
    let mut body = &endpoint_details.body;



    // let body = if let Some(body_str) = endpoint_details.body.as_deref() {
    //     serde_json::Value = serde_json::from_str(body_str)?;
    // }

    if debug {
        println!("endpoint_details parsed: {:#?}", endpoint_details);
    }
    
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
            
            if status.is_success() {
                // try to parse as JSON, fall back to wrapping the text
                let json: Value = res.json().await
                    .unwrap_or_else(|_| {
                        serde_json::json!({ "text": "non-json response" })
                    });
                // println!("{:#?}", json);
                return Ok(json);
            } else {
                let text = res.text().await?;
                return Err(anyhow::anyhow!("Request failed [{}]: {}", status, text));
            }
        },
        "POST" => {
            if debug { println!("POST")};
            let res = client.post(url)
                .timeout(timeout)
                .headers(headers)
                .json(&body)
                .send()
                .await?;
            
            if debug { println!("{:#?}", res)};
            let status = res.status();

            if status.is_success() {
                // try to parse as JSON, fall back to wrapping the text
                let json: Value = res.json().await
                    .unwrap_or_else(|_| {
                        serde_json::json!({ "text": "non-json response" })
                    });
                // println!("{:#?}", json);
                return Ok(json);
            } else {
                let text = res.text().await?;
                return Err(anyhow::anyhow!("Request failed [{}]: {}", status, text));
            }
        },
        _ => {
            println!("Other method");
            return Err(anyhow::anyhow!("Unsupported method: {}", endpoint_details.request_method));
        }
    }

    // Ok(Value::Null)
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

pub fn load_enpoints(filename: &str) -> Result<HashMap<String, EndpointDetails>, Box<dyn std::error::Error>> {
    // let cwd = std::env::current_dir().unwrap_or_default();
    // eprintln!("Attempting to open '{filename}' relative to CWD: {}", cwd.display());

    let reader = File::open(filename)?;
    let endpoints: HashMap<String, EndpointDetails> = serde_json::from_reader(reader)?;
    // println!("{:#?}", endpoints);
    
    Ok(endpoints)
}

// #[tokio::main]
// async fn main() -> Result<(), Box<dyn std::error::Error>> {
//     // read .env
//     dotenvy::dotenv()?;
//     let mut kargs: HashMap<String, String> = env::vars().collect();

//     let filename: &str = "test.json";
//     let endpoint: String = String::from("owners");
//     // kargs.insert("lat".to_string(), "".to_string());
//     // kargs.insert("lon".to_string(), "".to_string());
//     // kargs.insert("dist".to_string(), "5".to_string());

//     // Explicit scope to limit the file's lifetime
//     let endpoints = load_enpoints(filename)?;

//     if let Some(endpoint_details) = endpoints.get(&endpoint) {
//         // println!("{:#?}", endpoint_details);
//         _ = make_request(endpoint_details.clone(), Some(5), &kargs).await?;
//     } else {
//         println!("Endpoint {} not found", endpoint);
//     }    

//     Ok(())
// }
