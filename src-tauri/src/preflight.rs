//! Strict, side-effect-free parsing of the local runtime preflight contract.
//! A duplicate record used to silently replace the first value. Diagnostics must
//! not turn ambiguous or malformed output into an apparently verified runtime.

use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Report {
    pub(crate) exe: String,
    pub(crate) home: String,
    pub(crate) data: String,
    pub(crate) resolved: BTreeMap<String, String>,
}

pub(crate) fn parse(bytes: &[u8]) -> Result<Report, String> {
    if bytes.len() > 1024 * 1024 {
        return Err("Réponse de prévol trop volumineuse.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Réponse de prévol non UTF-8.")?;
    let mut paths = BTreeMap::new();
    let mut resolved = BTreeMap::new();
    for line in text.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        match fields.first().copied() {
            Some(key @ ("EXE" | "HOME" | "DATA")) => {
                if fields.len() != 2 || fields[1].trim().is_empty() || fields[1].contains('\0') {
                    return Err(format!("Chemin de prévol invalide : {key}."));
                }
                if paths.insert(key, fields[1].to_owned()).is_some() {
                    return Err(format!("Chemin de prévol dupliqué : {key}."));
                }
            }
            Some("ENV") => {
                if fields.len() != 3 || !(fields[1].starts_with("VICTORY_") || fields[1].starts_with("DARNER_"))
                    || !fields[1].bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                    || fields[2].contains('\0')
                {
                    return Err("Variable de prévol invalide.".into());
                }
                if resolved.insert(fields[1].to_owned(), fields[2].to_owned()).is_some() {
                    return Err(format!("Variable de prévol dupliquée : {}.", fields[1]));
                }
            }
            _ => {} // Runtime informational lines are not contract records.
        }
    }
    let mut take = |key| paths.remove(key).ok_or_else(|| format!("Chemin de prévol absent : {key}."));
    Ok(Report { exe: take("EXE")?, home: take("HOME")?, data: take("DATA")?, resolved })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "EXE\tD:\\candidat\\victory.exe\nHOME\tD:\\candidat\nDATA\tD:\\sauvegardes\nENV\tVICTORY_CARD_ALL\t1\nENV\tVICTORY_LEAVE_OUT\t\n";

    #[test]
    fn reads_valid_unicode_paths_and_empty_leave_out() {
        let text = GOOD.replace("sauvegardes", "sauvegardes-é");
        let r = parse(text.as_bytes()).unwrap();
        assert!(r.data.ends_with("sauvegardes-é"));
        assert_eq!(r.resolved.get("VICTORY_LEAVE_OUT").map(String::as_str), Some(""));
        assert_eq!(r.resolved["VICTORY_CARD_ALL"], "1");
    }

    #[test]
    fn rejects_duplicate_paths_even_if_identical() {
        assert!(parse(format!("{GOOD}EXE\tD:\\candidat\\victory.exe\n").as_bytes()).is_err());
    }

    #[test]
    fn rejects_conflicting_environment_instead_of_last_wins() {
        assert!(parse(format!("{GOOD}ENV\tVICTORY_CARD_ALL\t0\n").as_bytes()).is_err());
    }

    #[test]
    fn rejects_missing_or_empty_paths() {
        assert!(parse(GOOD.replace("HOME\tD:\\candidat\n", "").as_bytes()).is_err());
        assert!(parse(GOOD.replace("HOME\tD:\\candidat", "HOME\t").as_bytes()).is_err());
    }

    #[test]
    fn rejects_bad_record_arity_and_invalid_keys() {
        for bad in ["ENV\tVICTORY_CARD_ALL\n", "ENV\tPATH\t1\n", "ENV\tVICTORY_BAD-X\t1\n", "HOME\tx\ty\n"] {
            assert!(parse(format!("{GOOD}{bad}").as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_invalid_encoding_nul_and_oversized_output() {
        assert!(parse(&[0xff]).is_err());
        assert!(parse(format!("{GOOD}ENV\tVICTORY_X\t\0\n").as_bytes()).is_err());
        assert!(parse(&vec![b'x'; 1024 * 1024 + 1]).is_err());
    }

    #[test]
    fn accepts_crlf_and_ignores_non_contract_diagnostics() {
        let text = format!("runtime preflight\n{}", GOOD.replace('\n', "\r\n"));
        assert_eq!(parse(text.as_bytes()),parse(GOOD.as_bytes()));
    }
}
