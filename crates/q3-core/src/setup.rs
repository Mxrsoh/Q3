//! Empreinte des fichiers de setup : deux fichiers identiques au caractère près ont la
//! même empreinte, quel que soit leur nom.

use sha2::{Digest, Sha256};

/// SHA-256 du contenu, fins de ligne normalisées (un setup copié entre Windows et un
/// autre système garde la même empreinte).
pub fn setup_hash(content: &str) -> String {
    let normalized = content.replace("\r\n", "\n");
    let digest = Sha256::digest(normalized.trim_end().as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Nom de fichier sûr pour Windows.
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || "-_ .()".contains(c) { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').to_string();
    if trimmed.is_empty() { "setup".into() } else { trimmed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_ignores_line_endings() {
        assert_eq!(setup_hash("[A]\r\nVALUE=1\r\n"), setup_hash("[A]\nVALUE=1\n"));
        assert_ne!(setup_hash("[A]\nVALUE=1"), setup_hash("[A]\nVALUE=2"));
    }

    #[test]
    fn safe_names() {
        assert_eq!(safe_file_name("Marceau v3: pluie?"), "Marceau v3_ pluie_");
        assert_eq!(safe_file_name("..."), "setup");
    }
}
