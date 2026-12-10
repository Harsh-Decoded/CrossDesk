//! Rules for the unattended-access password (NIST SP 800-63B style: length + blocklist).

use thiserror::Error;

pub const MIN_PASSWORD_CHARS: usize = 8;
pub const MAX_PASSWORD_CHARS: usize = 128;

const COMMON_PASSWORDS: [&str; 20] = [
    "password",
    "12345678",
    "123456789",
    "1234567890",
    "qwertyui",
    "qwerty123",
    "password1",
    "11111111",
    "00000000",
    "iloveyou",
    "abc12345",
    "abcdefgh",
    "sunshine",
    "princess",
    "football",
    "baseball",
    "welcome1",
    "admin123",
    "letmein1",
    "crossdesk",
];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PasswordPolicyError {
    #[error("password must be at least {MIN_PASSWORD_CHARS} characters")]
    TooShort,
    #[error("password must be at most {MAX_PASSWORD_CHARS} characters")]
    TooLong,
    #[error("password is too common")]
    TooCommon,
    #[error("password must not repeat a single character")]
    SingleCharacter,
}

pub fn validate_access_password(password: &str) -> Result<(), PasswordPolicyError> {
    let length = password.chars().count();
    if length < MIN_PASSWORD_CHARS {
        return Err(PasswordPolicyError::TooShort);
    }
    if length > MAX_PASSWORD_CHARS {
        return Err(PasswordPolicyError::TooLong);
    }
    let lowered = password.to_lowercase();
    if COMMON_PASSWORDS.contains(&lowered.as_str()) {
        return Err(PasswordPolicyError::TooCommon);
    }
    let mut chars = password.chars();
    if let Some(first) = chars.next()
        && chars.all(|c| c == first)
    {
        return Err(PasswordPolicyError::SingleCharacter);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_reasonable_password() {
        assert_eq!(validate_access_password("blue-river-42"), Ok(()));
    }

    #[test]
    fn rejects_short_password() {
        assert_eq!(
            validate_access_password("abc"),
            Err(PasswordPolicyError::TooShort)
        );
    }

    #[test]
    fn rejects_long_password() {
        let long = "a1".repeat(MAX_PASSWORD_CHARS);
        assert_eq!(
            validate_access_password(&long),
            Err(PasswordPolicyError::TooLong)
        );
    }

    #[test]
    fn rejects_common_password_case_insensitive() {
        assert_eq!(
            validate_access_password("PassWord"),
            Err(PasswordPolicyError::TooCommon)
        );
    }

    #[test]
    fn rejects_repeated_character() {
        assert_eq!(
            validate_access_password("zzzzzzzzzz"),
            Err(PasswordPolicyError::SingleCharacter)
        );
    }

    #[test]
    fn counts_unicode_characters_not_bytes() {
        assert_eq!(
            validate_access_password("ünïcödé"),
            Err(PasswordPolicyError::TooShort)
        );
        assert_eq!(validate_access_password("ünïcödé!"), Ok(()));
    }
}
