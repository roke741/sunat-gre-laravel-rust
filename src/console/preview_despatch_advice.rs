use std::path::PathBuf;

use laravel::console::{Console, command};
use serde_json::Value;

use crate::config::sunat::Sunat;
use crate::services::despatch_advices::{IssueError, build_signed, load_certificate};
use crate::sunat::packaging::file_name;
use crate::sunat::signing::verify;
use crate::sunat::xsd::xsd_errors;

const DEFAULT_FOLDER: &str = "storage/app/private/preview";

/// Validate, build and sign a despatch advice from a JSON file without storing or sending it.
#[command("despatch-advice:preview")]
pub async fn preview_despatch_advice(
    /// Path to the JSON you would POST to the API.
    path: PathBuf,
    /// Folder for the signed XML.
    #[arg(long)]
    out: Option<PathBuf>,
    console: &mut Console,
) -> laravel::Result<u8> {
    match preview(&path, out.unwrap_or_else(|| DEFAULT_FOLDER.into())) {
        Ok(name) => {
            console.line(format!("OK {name} — signature verified, XSD valid"));
            Ok(0)
        }
        Err(problems) => {
            for problem in problems {
                console.error(problem);
            }
            Ok(1)
        }
    }
}

fn preview(path: &PathBuf, folder: PathBuf) -> Result<String, Vec<String>> {
    let json = std::fs::read_to_string(path).map_err(|e| vec![format!("Could not read {}: {e}", path.display())])?;
    let input: Value =
        serde_json::from_str(&json).map_err(|e| vec![format!("{} is not valid JSON: {e}", path.display())])?;

    let (document, signed) = build_signed(&input).map_err(describe)?;
    let sunat = laravel::config().section::<Sunat>().clone();
    load_certificate(&sunat)
        .and_then(|certificate| verify(&signed.xml, &certificate))
        .map_err(|e| vec![e.to_string()])?;
    let errors = xsd_errors(&signed.xml).map_err(|e| vec![e.to_string()])?;
    if !errors.is_empty() {
        return Err(errors);
    }

    let name = file_name(&sunat.ruc, document.type_code, &document.series, document.number);
    let name = format!("{name}.xml");
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(folder.join(&name), &signed.xml))
        .map_err(|e| vec![format!("Could not write to {}: {e}", folder.display())])?;
    Ok(name)
}

fn describe(error: IssueError) -> Vec<String> {
    match error {
        IssueError::Validation(errors) => errors
            .0
            .into_iter()
            .flat_map(|(path, messages)| messages.into_iter().map(move |message| format!("{path}: {message}")))
            .collect(),
        error => vec![error.to_string()],
    }
}
