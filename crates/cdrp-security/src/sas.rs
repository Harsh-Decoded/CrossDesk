//! Short authentication string (SAS).
//!
//! Both ends derive a 6-digit code from TLS keying material. In attended mode the
//! host user and the viewer user see the same code; a man-in-the-middle sits on two
//! different TLS sessions and cannot make the codes match.

const CODE_MODULUS: u32 = 1_000_000;

/// Formats exporter bytes as `123 456`.
pub fn short_auth_code(exported_keying_material: &[u8]) -> String {
    let mut first_four = [0u8; 4];
    for (slot, byte) in first_four.iter_mut().zip(exported_keying_material) {
        *slot = *byte;
    }
    let number = u32::from_be_bytes(first_four) % CODE_MODULUS;
    format!("{:03} {:03}", number / 1000, number % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_six_digits_with_space() {
        let code = short_auth_code(&[0xff; 32]);
        assert_eq!(code.len(), 7);
        assert_eq!(code.chars().nth(3), Some(' '));
        assert!(code.replace(' ', "").chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn code_is_deterministic_and_pads_zeros() {
        assert_eq!(short_auth_code(&[0, 0, 0, 7]), "000 007");
        assert_eq!(
            short_auth_code(&[1, 2, 3, 4]),
            short_auth_code(&[1, 2, 3, 4])
        );
    }

    #[test]
    fn short_input_does_not_panic() {
        assert_eq!(short_auth_code(&[]), "000 000");
    }
}
