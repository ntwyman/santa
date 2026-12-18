//! Manifest parsing: string of '1'..'9' / 'C' -> weight in lbs per house.

/// Parse a manifest into per-house weights (lbs). Surrounding whitespace is
/// trimmed; any other unexpected character is an error, because silently
/// skipping it would shift every later index.
pub fn parse(input: &str) -> Result<Vec<u32>, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("manifest is empty".into());
    }
    s.bytes()
        .enumerate()
        .map(|(i, b)| match b {
            b'1'..=b'9' => Ok(5 * u32::from(b - b'0')),
            b'C' => Ok(2),
            _ => Err(format!("invalid character {:?} at index {i}", b as char)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_children_and_coal() {
        assert_eq!(parse("21C9").unwrap(), vec![10, 5, 2, 45]);
    }

    #[test]
    fn trims_surrounding_whitespace() {
        assert_eq!(parse("  1C\n").unwrap(), vec![5, 2]);
    }

    #[test]
    fn rejects_zero_lowercase_and_inner_whitespace() {
        assert!(parse("102").is_err());
        assert!(parse("1c2").is_err());
        assert!(parse("1 2").is_err());
    }

    #[test]
    fn rejects_empty() {
        assert!(parse("  \n").is_err());
    }
}
