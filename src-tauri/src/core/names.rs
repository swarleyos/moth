//! Names that become files and folders.

/// Whether a `/`-separated path stays inside its folder and works on every system.
pub fn is_safe_path(path: &str) -> bool {
    path.len() <= 200
        && path.split('/').all(|part| {
            let stem = part.split('.').next().unwrap_or_default().to_lowercase();
            let device = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
                || (stem.len() == 4
                    && (stem.starts_with("com") || stem.starts_with("lpt"))
                    && stem.ends_with(|c: char| c.is_ascii_digit()));
            !part.is_empty()
                && !part.starts_with(['.', ' '])
                && !part.ends_with(['.', ' '])
                && !device
                && part
                    .chars()
                    .all(|c| c.is_alphanumeric() || " ._-()+@".contains(c))
        })
}

/// Checks a name that the user gives to something of their own.
pub fn check(name: &str) -> Result<(), String> {
    if name.chars().count() <= 40 && !name.contains('/') && is_safe_path(name) {
        Ok(())
    } else {
        Err("use up to 40 letters, numbers, spaces and dashes for the name".into())
    }
}
