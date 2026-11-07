use std::collections::HashMap;
use std::env;
use clap::Parser;

mod md_requests;
use crate::md_requests::load_enpoints;
use crate::md_requests::make_request;

// Command line arguments
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Cli {
    // Path to the .env file
    #[arg(long, default_value = ".env", help = "The -env filename")]
    env_file: String,
    // Path to the endpoints JSON file
    #[arg(short, long, default_value = "test.json", help = "The filename containing the Endpoins")]
    file: String,
    // Endpoint name to call
    #[arg(short, long, default_value = "NASA_NEO_FEED")]
    endpoint: String,
    // Extra key=value pairs passed to the request (e.g. lat=40.7 lon=-74.0)
    #[arg(trailing_var_arg = true)]
    kargs: Vec<String>,
    #[clap(short, long, help = "Debug")]
    debug: bool,
    #[clap(short, long, help = "Return Headers")]
    return_headers: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    // println!("{:#?}", cli);

    // read .env
    // dotenvy::dotenv()?;
    if let Err(e) = dotenvy::from_filename(&cli.env_file) {
        eprintln!("Warning: failed to load env file: {e}");
    }

    let mut kargs: HashMap<String, String> = env::vars().collect();
    // println!("{:#?}", kargs);

    // remaining positional args are key=value pairs that override/extend kargs
    for arg in &cli.kargs {
        if let Some((key, value)) = arg.split_once('=') {
            kargs.insert(key.to_string(), value.to_string());
        } else {
            eprintln!("Ignoring malformed argument (expected key=value): {}", arg);
        }
    }

    // Explicit scope to limit the file's lifetime
    let endpoints = load_enpoints(&cli.file)?;

    if let Some(endpoint_details) = endpoints.get(&cli.endpoint) {
        // println!("{:#?}", endpoint_details);
        let output = make_request(endpoint_details.clone(), Some(5), &kargs, Some(cli.debug), Some(cli.return_headers)).await?;
        println!("{:#}", output);
    } else {
        println!("Endpoint {} not found", cli.endpoint);
    }    

    Ok(())
}
