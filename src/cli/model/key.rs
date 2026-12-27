use std::io::Read;

use crate::config;
use crate::i18n::{tr, tr_args};
use crate::models;
use crate::system::secrets;

pub(super) fn set_key(args: &[String]) -> Result<(), String> {
    let cfg = config::Config::load();
    let provider = models::resolve_provider(&cfg.provider)?;
    let Some(value) = read_api_key(args)? else {
        secrets::clear_api_key(provider.id())
            .map_err(|error| tr_args("Error clearing API key: {}", &[error]))?;
        cfg.save()
            .map_err(|error| tr_args("Error saving config: {}", &[error]))?;
        println!("{}", tr("API key cleared."));
        return Ok(());
    };
    secrets::set_api_key(provider.id(), &value)
        .map_err(|error| tr_args("Error storing API key: {}", &[error]))?;
    cfg.save()
        .map_err(|error| tr_args("Error saving config: {}", &[error]))?;
    println!("{}", tr("API key stored in system keyring."));
    Ok(())
}

fn read_api_key(args: &[String]) -> Result<Option<String>, String> {
    if let Some(value) = args.get(3) {
        if !value.is_empty() {
            eprintln!(
                "{}",
                tr(
                    "[woman] warning: passing the API key as an argument exposes it in shell history; pipe it on stdin instead."
                )
            );
        }
        return Ok((!value.is_empty()).then(|| value.clone()));
    }

    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| tr_args("Error reading API key from stdin: {}", &[error.to_string()]))?;
    let key = input.trim();
    if key.is_empty() {
        Err(tr("Error: no API key provided on stdin."))
    } else {
        Ok(Some(key.to_string()))
    }
}
